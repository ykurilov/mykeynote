use mk_model::*;

use crate::apply::apply;
use crate::media_file::{extract_video_poster_bytes, prepare_audio, prepare_video};
use crate::picture::prepare_picture;
use crate::{history_title, ChangeSummary, Command, CommandResult, CoreError, ExecOptions, HistoryState, HistorySteps, REDO, UNDO};

/// Сколько шагов отмены хранить.
pub const HISTORY_LIMIT: usize = 500;

/// Результат применения команды, отмены или повтора.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    pub result: CommandResult,
    pub change: ChangeSummary,
}

struct HistoryEntry {
    label: String,
    /// Состояние, к которому вернёт этот шаг.
    snapshot: Presentation,
    snapshot_state: u64,
    coalesce_key: Option<String>,
}

/// Один документ и его история отмены/повтора.
///
/// История хранит снимки презентации. Снимок дешёвый: слайды и тема в `Arc`,
/// неизменённые части общие. Медиафайлы в историю не входят.
pub struct Session {
    document: Document,
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    /// Номер текущего состояния; у каждого нового состояния свой номер.
    state: u64,
    next_state: u64,
    saved_state: Option<u64>,
    revision: u64,
    /// У копии «Дублировать» — состояние, с которого она началась.
    copy_state: Option<u64>,
}

impl Session {
    /// Новый сеанс; документ считается сохранённым (не «грязным»).
    pub fn new(mut document: Document) -> Self {
        // Встроенные картинки, на которые документ ссылается (образцы фото, фактуры темы):
        // и в файлах, которые их не хранят. Чужих тем здесь нет, как у Keynote.
        mk_themes::add_builtin_media_for(&mut document);
        // Как в Keynote: у каждого открытого документа свой миг для СЕГОДНЯ, ТДАТА и СЛЧИС;
        // открытие другого его не сдвигает. Все пути появления документа идут через сеанс.
        document.presentation.formula_moment = mk_model::DocumentMoment::opened_now();
        // Котировки АКЦИЯ Keynote обновляет при открытии документа.
        mk_model::forget_stock_quotes();
        Self { document, undo_stack: Vec::new(), redo_stack: Vec::new(), state: 0, next_state: 1, saved_state: Some(0), revision: 0, copy_state: None }
    }

    /// Копия чужого документа («Дублировать»): с первой минуты «тронута», и
    /// закрыть её молча нельзя. `written` — копия уже записана в файл (черновик):
    /// правок сверх файла нет. Без файла она «изменена».
    pub fn copied(document: Document, written: bool) -> Self {
        Self { revision: 1, saved_state: written.then_some(0), copy_state: Some(0), ..Self::new(document) }
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub(crate) fn document_mut_media(&mut self) -> &mut MediaLibrary {
        &mut self.document.media
    }

    pub fn presentation(&self) -> &Presentation {
        &self.document.presentation
    }

    /// Документ до последнего шага отмены (склеенный шаг — до его начала); истории нет — `None`.
    pub fn before_last_step(&self) -> Option<&Presentation> {
        self.undo_stack.last().map(|e| &e.snapshot)
    }

    /// Выполнить команду. При ошибке документ не меняется.
    pub fn execute(&mut self, cmd: Command, opts: &ExecOptions) -> Result<Applied, CoreError> {
        if let Some(view) = view_only(&cmd) {
            return Ok(self.set_view(view));
        }
        let label = cmd.label_in(&self.document.presentation);
        let mut next = self.document.presentation.clone();
        let mut result = CommandResult::default();
        apply(&mut next, &self.document.media, cmd, &mut result)?;

        let change = ChangeSummary::compute(&self.document.presentation, &next);
        let coalesce = matches!(
            (&opts.coalesce_key, self.undo_stack.last()),
            (Some(k), Some(top)) if self.redo_stack.is_empty() && top.coalesce_key.as_ref() == Some(k)
        );
        if !coalesce {
            if let Some(top) = self.undo_stack.last_mut() {
                top.coalesce_key = None;
            }
            let previous = std::mem::replace(&mut self.document.presentation, next);
            self.undo_stack.push(HistoryEntry { label, snapshot: previous, snapshot_state: self.state, coalesce_key: opts.coalesce_key.clone() });
            if self.undo_stack.len() > HISTORY_LIMIT {
                self.undo_stack.remove(0);
            }
        } else {
            self.document.presentation = next;
        }
        self.redo_stack.clear();
        self.state = self.next_state;
        self.next_state += 1;
        self.revision += 1;
        result.revision = self.revision;
        Ok(Applied { result, change })
    }

    /// Выполнить команду, добавив перед ней медиафайлы, которых в документе нет
    /// (вставка из другого документа). При ошибке не меняются ни документ, ни его медиа.
    /// Вторым — добавленные файлы.
    pub fn execute_with_media(&mut self, cmd: Command, media: Vec<MediaEntry>, opts: &ExecOptions) -> Result<(Applied, Vec<MediaInfo>), CoreError> {
        let missing: Vec<MediaEntry> = media.into_iter().filter(|e| !self.document.media.contains(&e.info.id)).collect();
        if missing.is_empty() {
            return Ok((self.execute(cmd, opts)?, Vec::new()));
        }
        let added: Vec<MediaInfo> = missing.iter().map(|e| e.info.clone()).collect();
        let mut with_media = self.document.media.clone();
        for entry in missing {
            with_media.insert_entry(entry);
        }
        let before = std::mem::replace(&mut self.document.media, with_media);
        match self.execute(cmd, opts) {
            Ok(applied) => Ok((applied, added)),
            Err(e) => {
                self.document.media = before;
                Err(e)
            }
        }
    }

    /// Вернуть документ к версии файла («Вернуть к версии»): один шаг отмены,
    /// как правка. Картинки версии добавляются в библиотеку; вид окна — нынешний.
    pub fn restore(&mut self, version: Document) -> Applied {
        let Document { mut presentation, media } = version;
        for entry in media.iter() {
            self.document.media.insert(entry.bytes.to_vec(), &entry.info.mime, entry.info.pixel_size);
        }
        presentation.view = self.document.presentation.view.clone();
        self.replace_presentation(presentation, "восстановление версии")
    }

    /// «Уменьшить размер файла»: ссылки на крупные картинки ведут на уменьшенные
    /// копии ([`crate::file_size::smaller_images`]). Один шаг отмены; прежние картинки
    /// остаются в библиотеке для отмены, в файл попадают только используемые.
    /// `None` — уменьшать нечего.
    pub fn use_smaller_images(&mut self, replacements: &[crate::file_size::MediaReplacement]) -> Option<Applied> {
        let plan = crate::file_size::ReducePlan { images: replacements.to_vec(), media: Default::default() };
        self.apply_reduce_plan(&plan)
    }

    /// «Уменьшить размер файла»: применяет уменьшенные картинки, фильмы и аудио одним шагом отмены;
    /// прежние медиафайлы остаются в библиотеке для отмены, в файл попадают только используемые.
    /// Если презентация фактически не изменилась, библиотека медиа не трогается.
    pub fn apply_reduce_plan(&mut self, plan: &crate::file_size::ReducePlan) -> Option<Applied> {
        if plan.is_empty() {
            return None;
        }
        let mut next = crate::file_size::replace_media(&self.document.presentation, &plan.images);
        let media_changed = crate::file_size::apply_media_plan_to_presentation(&mut next, &plan.media);
        if next == self.document.presentation {
            return None;
        }
        for (_, entry) in &plan.images {
            self.document.media.insert_entry(entry.clone());
        }
        if media_changed {
            crate::file_size::insert_media_plan_entries(&mut self.document.media, &plan.media);
        }
        Some(self.replace_presentation(next, "уменьшение размера файла"))
    }

    /// Заменить презентацию целиком одним шагом отмены.
    fn replace_presentation(&mut self, presentation: Presentation, label: &str) -> Applied {
        let change = ChangeSummary::compute(&self.document.presentation, &presentation);
        if let Some(top) = self.undo_stack.last_mut() {
            top.coalesce_key = None;
        }
        let previous = std::mem::replace(&mut self.document.presentation, presentation);
        self.undo_stack.push(HistoryEntry { label: label.into(), snapshot: previous, snapshot_state: self.state, coalesce_key: None });
        if self.undo_stack.len() > HISTORY_LIMIT {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.state = self.next_state;
        self.next_state += 1;
        self.revision += 1;
        Applied { result: CommandResult { revision: self.revision, ..Default::default() }, change }
    }

    /// Вид окна пишется в файл вместе с документом, но, как у Keynote, мимо
    /// истории отмены и не помечает его изменённым («— Изменено» не появляется).
    fn set_view(&mut self, view: ViewSettings) -> Applied {
        self.document.presentation.view = view;
        self.revision += 1;
        Applied { result: CommandResult { revision: self.revision, ..Default::default() }, change: ChangeSummary::default() }
    }

    pub fn undo(&mut self) -> Option<Applied> {
        let entry = self.undo_stack.pop()?;
        let redo = self.swap_to(entry);
        self.redo_stack.push(redo.0);
        Some(redo.1)
    }

    pub fn redo(&mut self) -> Option<Applied> {
        let entry = self.redo_stack.pop()?;
        let undo = self.swap_to(entry);
        self.undo_stack.push(undo.0);
        Some(undo.1)
    }

    /// Перейти к состоянию из записи истории; вернуть запись для обратного пути.
    fn swap_to(&mut self, mut entry: HistoryEntry) -> (HistoryEntry, Applied) {
        // Вид окна отмена не трогает.
        entry.snapshot.view = self.document.presentation.view.clone();
        let change = ChangeSummary::compute(&self.document.presentation, &entry.snapshot);
        let current = std::mem::replace(&mut self.document.presentation, entry.snapshot);
        let back = HistoryEntry { label: entry.label, snapshot: current, snapshot_state: self.state, coalesce_key: None };
        self.state = entry.snapshot_state;
        self.revision += 1;
        (back, Applied { result: CommandResult { revision: self.revision, ..Default::default() }, change })
    }

    /// Закрыть текущий сливаемый шаг (конец перетаскивания, ввода текста).
    pub fn seal_coalescing(&mut self) {
        if let Some(top) = self.undo_stack.last_mut() {
            top.coalesce_key = None;
        }
    }

    pub fn history(&self) -> HistoryState {
        let undo_label = self.undo_stack.last().map(|e| e.label.clone());
        let redo_label = self.redo_stack.last().map(|e| e.label.clone());
        HistoryState {
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
            undo_title: history_title(UNDO, undo_label.as_deref()),
            redo_title: history_title(REDO, redo_label.as_deref()),
            undo_label,
            redo_label,
        }
    }

    /// Все шаги отмены и повтора с подписями, сначала самые свежие.
    pub fn history_steps(&self) -> HistorySteps {
        let labels = |stack: &Vec<HistoryEntry>| stack.iter().rev().map(|e| e.label.clone()).collect();
        HistorySteps { undo: labels(&self.undo_stack), redo: labels(&self.redo_stack) }
    }

    /// Растёт при каждом изменении, включая отмену и повтор.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Копия «Дублировать», которую ещё не правили (или правки отменены).
    pub fn is_untouched_copy(&self) -> bool {
        self.copy_state == Some(self.state)
    }

    pub fn is_dirty(&self) -> bool {
        self.saved_state != Some(self.state)
    }

    pub fn mark_saved(&mut self) {
        self.saved_state = Some(self.state);
    }

    /// Метка нынешнего состояния: её берут вместе с копией документа для записи.
    pub fn save_mark(&self) -> SaveMark {
        SaveMark(self.state)
    }

    /// Записано состояние с меткой `mark`. Правки, сделанные после неё, пока
    /// шла запись, оставляют документ изменённым; отмена до неё — «сохранено».
    pub fn mark_saved_as(&mut self, mark: SaveMark) {
        self.saved_state = Some(mark.0);
    }

    /// Добавить картинку (вне истории отмены). Тип и размер определяются по содержимому;
    /// TIFF, HEIC, AVIF, BMP, JPEG 2000 и PDF становятся PNG или JPEG — см. [`prepare_picture`].
    pub fn add_media(&mut self, bytes: Vec<u8>) -> Result<MediaInfo, CoreError> {
        let (info, _note) = self.add_media_with(bytes, crate::MediaInsertOptions::default())?;
        Ok(info)
    }

    /// Добавить картинку с учётом настроек форматов при вставке; возвращает также пояснение при преобразовании.
    pub fn add_media_with(&mut self, bytes: Vec<u8>, opts: crate::MediaInsertOptions) -> Result<(MediaInfo, Option<crate::ConversionNote>), CoreError> {
        let mut p = crate::picture::prepare_picture_with(bytes, opts)?;
        let note = p.conversion_note.take();
        Ok((self.insert_prepared_picture(p), note))
    }

    /// Вставить уже подготовленную картинку в медиатеку документа.
    pub fn insert_prepared_picture(&mut self, p: crate::PreparedPicture) -> MediaInfo {
        let id = self.document.media.insert(p.bytes, p.mime, p.pixel_size);
        self.document.media.get(&id).expect("только что добавлен").info.clone()
    }

    /// Добавить уже подготовленный файл другого документа как есть (без копирования буфера).
    pub fn add_prepared_media(&mut self, entry: MediaEntry) -> MediaInfo {
        let id = self.document.media.insert_entry(entry);
        self.document.media.get(&id).expect("только что добавлен").info.clone()
    }

    /// Вставить уже подготовленный видеофайл (с опциональным постер-кадром) в медиатеку.
    pub fn insert_prepared_video(&mut self, v: crate::media_file::PreparedVideo) -> (MediaInfo, Option<MediaInfo>) {
        let vid = self.document.media.insert_prehashed(v.id, v.bytes, v.mime, v.pixel_size, v.duration_ms);
        let poster = v.poster.map(|p| {
            let pid = self.document.media.insert(p.bytes, p.mime, p.pixel_size);
            self.document.media.get(&pid).expect("только что добавлен").info.clone()
        });
        let info = self.document.media.get(&vid).expect("только что добавлен").info.clone();
        (info, poster)
    }

    /// Вставить уже подготовленный звуковой файл в медиатеку.
    pub fn insert_prepared_audio(&mut self, a: crate::media_file::PreparedAudio) -> MediaInfo {
        let id = self.document.media.insert_prehashed(a.id, a.bytes, a.mime, None, a.duration_ms);
        self.document.media.get(&id).expect("только что добавлен").info.clone()
    }

    /// Сохранить постер подготовленного «Видео из интернета» в медиатеке и вернуть метаданные.
    pub fn insert_prepared_web_video(&mut self, raw: crate::PreparedWebVideoRaw) -> crate::PreparedWebVideo {
        let poster = raw.poster.map(|p| {
            let pid = self.document.media.insert(p.bytes, p.mime, p.pixel_size);
            self.document.media.get(&pid).expect("только что добавлен").info.clone()
        });
        crate::PreparedWebVideo {
            url: raw.parsed.canonical_url,
            provider: raw.parsed.provider,
            video_id: raw.parsed.video_id,
            hash: raw.parsed.hash,
            start_sec: raw.parsed.start_sec,
            title: raw.title,
            author: raw.author,
            poster,
            pixel_size: raw.pixel_size,
            offline: raw.offline,
        }
    }

    /// Добавить видеофайл (MP4, MOV, M4V) в документ из буфера.
    pub fn add_video(&mut self, bytes: Vec<u8>) -> Result<(MediaInfo, Option<MediaInfo>), CoreError> {
        let v = prepare_video(bytes)?;
        Ok(self.insert_prepared_video(v))
    }

    /// Потоково добавить видеофайл по пути на диске (без двойной копии и с постер-кадром через AVFoundation на macOS).
    pub fn add_video_from_path(&mut self, path: &std::path::Path) -> Result<(MediaInfo, Option<MediaInfo>), CoreError> {
        let (info, poster, _note) = self.add_video_from_path_with(path, crate::MediaInsertOptions::default())?;
        Ok((info, poster))
    }

    /// Потоково добавить видеофайл по пути на диске с учётом настроек форматов при вставке;
    /// возвращает также пояснение при перекодировании.
    pub fn add_video_from_path_with(
        &mut self,
        path: &std::path::Path,
        opts: crate::MediaInsertOptions,
    ) -> Result<(MediaInfo, Option<MediaInfo>, Option<crate::ConversionNote>), CoreError> {
        let mut v = crate::media_file::prepare_video_path_with(path, opts)?;
        let note = v.conversion_note.take();
        let (info, poster) = self.insert_prepared_video(v);
        Ok((info, poster, note))
    }

    /// Добавить звуковой файл для слайда (MP3, M4A, AAC, WAV, AIFF, CAF, FLAC) из буфера.
    pub fn add_slide_audio(&mut self, bytes: Vec<u8>) -> Result<MediaInfo, CoreError> {
        let a = prepare_audio(bytes)?;
        Ok(self.insert_prepared_audio(a))
    }

    /// Потоково добавить звуковой файл для слайда по пути на диске.
    pub fn add_slide_audio_from_path(&mut self, path: &std::path::Path) -> Result<MediaInfo, CoreError> {
        let (info, _note) = self.add_slide_audio_from_path_with(path, crate::MediaInsertOptions::default())?;
        Ok(info)
    }

    /// Потоково добавить звуковой файл для слайда по пути на диске с учётом настроек форматов при вставке;
    /// возвращает также пояснение при перекодировании.
    pub fn add_slide_audio_from_path_with(
        &mut self,
        path: &std::path::Path,
        opts: crate::MediaInsertOptions,
    ) -> Result<(MediaInfo, Option<crate::ConversionNote>), CoreError> {
        let mut a = crate::media_file::prepare_audio_path_with(path, opts)?;
        let note = a.conversion_note.take();
        Ok((self.insert_prepared_audio(a), note))
    }

    /// Извлечь кадр-заставку для уже добавленного видео в момент `time_ms` и положить в медиатеку.
    pub fn extract_video_poster(&mut self, media: &MediaId, time_ms: u64) -> Result<Option<MediaInfo>, CoreError> {
        let entry = self.document.media.get(media).ok_or_else(|| CoreError::MediaNotFound(media.clone()))?.clone();
        let Some(jpg) = extract_video_poster_bytes(&entry.bytes, &entry.info.mime, time_ms) else {
            return Ok(None);
        };
        let p = prepare_picture(jpg)?;
        let pid = self.document.media.insert(p.bytes, p.mime, p.pixel_size);
        Ok(Some(self.document.media.get(&pid).expect("только что добавлен").info.clone()))
    }

    /// Голос записи показа (вне истории отмены). Тип — от записывающего,
    /// без параметров кодека: `audio/webm;codecs=opus` → `audio/webm`.
    pub fn add_audio(&mut self, bytes: Vec<u8>, mime: &str) -> Result<MediaInfo, CoreError> {
        let mime = mime.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
        if !mime.starts_with("audio/") || extension_for_mime(&mime) == "bin" {
            return Err(CoreError::Invalid(format!("голос записи должен быть звуком m4a, webm или mp3, а не {mime}")));
        }
        if bytes.is_empty() {
            return Err(CoreError::Invalid("голос записи пустой".into()));
        }
        let id = self.document.media.insert(bytes, &mime, None);
        Ok(self.document.media.get(&id).expect("только что добавлен").info.clone())
    }

    /// Добавить звуковой файл для саундтрека (вне истории отмены). Тип — по содержимому.
    pub fn add_soundtrack_audio(&mut self, bytes: Vec<u8>) -> Result<MediaInfo, CoreError> {
        let (info, _note) = self.add_soundtrack_audio_with(bytes, crate::MediaInsertOptions::default())?;
        Ok(info)
    }

    /// Добавить звуковой файл для саундтрека с учётом настроек форматов при вставке;
    /// CAF/FLAC (и AIFF при оптимизации) переводятся в M4A, возвращается пояснение.
    pub fn add_soundtrack_audio_with(
        &mut self,
        bytes: Vec<u8>,
        opts: crate::MediaInsertOptions,
    ) -> Result<(MediaInfo, Option<crate::ConversionNote>), CoreError> {
        let mut a = crate::media_file::prepare_audio_with(bytes, opts)?;
        let note = a.conversion_note.take();
        Ok((self.insert_prepared_audio(a), note))
    }
}

/// Команда меняет только вид окна (и пакет агента из одних таких команд) — новый вид.
fn view_only(cmd: &Command) -> Option<ViewSettings> {
    match cmd {
        Command::SetView { view } => Some(view.clone()),
        Command::Batch { commands, .. } => commands.iter().map(view_only).collect::<Option<Vec<_>>>()?.pop(),
        _ => None,
    }
}

/// Состояние документа, взятое для записи на диск; см. [`Session::save_mark`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaveMark(u64);
