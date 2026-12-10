//! Строки таблиц с формулами дорастают под показанный результат — после ввода в ячейку
//! и после прихода котировок. Растут только формулы, чья ячейка или показанное значение
//! изменились: высоту, заданную вручную ниже текста, несвязанная правка не трогает.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

use mk_core::{Command, CoreError, DocId, ExecOptions, Workspace, WorkspaceEvent};
use mk_model::{Presentation, ShownFormula, SlideId, SlideObject};
use mk_render::FontLibrary;

/// Что формулы показывали на слайдах документов — «до» для котировок: они меняют
/// результат без правки документа. Обновляется после каждой правки.
#[derive(Default)]
pub struct FormulaSeen(Mutex<HashMap<DocId, HashMap<SlideId, Vec<ShownFormula>>>>);

impl FormulaSeen {
    /// Запомнить показанное на слайдах `slides` (`None` — на всех), забыть удалённые.
    fn remember(&self, doc: &DocId, p: &Presentation, slides: Option<&[SlideId]>, removed: &[SlideId]) {
        let shown: Vec<(SlideId, Vec<ShownFormula>)> = p.in_document(|| {
            p.slides.iter().filter(|s| slides.is_none_or(|ids| ids.contains(&s.id))).map(|s| (s.id.clone(), mk_model::shown_formulas(&s.objects))).collect()
        });
        let mut all = self.0.lock().unwrap();
        let mine = all.entry(doc.clone()).or_default();
        if slides.is_none() {
            mine.clear();
        }
        mine.extend(shown);
        for id in removed {
            mine.remove(id);
        }
    }

    fn get(&self, doc: &DocId, slide: &SlideId) -> Option<Vec<ShownFormula>> {
        self.0.lock().unwrap().get(doc)?.get(slide).cloned()
    }

    fn forget(&self, doc: &DocId) {
        self.0.lock().unwrap().remove(doc);
    }
}

/// Следить за документами: после открытия и каждой правки запоминать показанное формулами.
pub fn watch(workspace: &Arc<Workspace>, seen: Arc<FormulaSeen>) {
    let ws: Weak<Workspace> = Arc::downgrade(workspace);
    workspace.subscribe(move |event| {
        let Some(ws) = ws.upgrade() else { return };
        let (doc, slides, removed) = match event {
            WorkspaceEvent::DocumentOpened { doc, .. } => (doc, None, Vec::new()),
            WorkspaceEvent::DocumentChanged(c) if c.change.document_changed || c.change.slide_order_changed => (&c.doc, None, Vec::new()),
            WorkspaceEvent::DocumentChanged(c) => (&c.doc, Some(c.change.changed_slides.clone()), c.change.removed_slides.clone()),
            WorkspaceEvent::DocumentClosed { doc } => return seen.forget(doc),
            _ => return,
        };
        let _ = ws.read(doc, |s| seen.remember(doc, s.presentation(), slides.as_deref(), &removed));
    });
}

/// После ввода (`slide`) «до» — документ перед шагом ввода; после котировок (`None`, все
/// слайды) — запомненное показанное. Считаем и применяем под одним замком документа,
/// все слайды — одним шагом отмены. Ответ — выросло ли что-нибудь.
pub fn grow(workspace: &Workspace, seen: &FormulaSeen, fonts: &FontLibrary, doc: &DocId, slide: Option<&SlideId>, opts: &ExecOptions) -> Result<bool, CoreError> {
    let applied = workspace.execute_computed(doc, opts, |s| {
        let p = s.presentation();
        let before = |id: &SlideId| match slide {
            Some(_) => s.before_last_step().map(|b| b.slide(id).map(|was| p.in_document(|| mk_model::shown_formulas(&was.objects))).unwrap_or_default()),
            None => seen.get(doc, id),
        };
        let command = command(p, slide, fonts, before);
        if slide.is_none() {
            // Котировки не правят документ: показанное сейчас — «до» для следующих.
            seen.remember(doc, p, None, &[]);
        }
        command
    })?;
    Ok(applied.is_some())
}

/// Одна команда (один шаг отмены), растящая строки формул на слайдах; `None` — расти нечему.
fn command(p: &Presentation, only: Option<&SlideId>, fonts: &FontLibrary, before: impl Fn(&SlideId) -> Option<Vec<ShownFormula>>) -> Option<Command> {
    let mut commands: Vec<Command> = rows_to_grow(p, only, fonts, before).into_iter().map(|(slide, objects)| Command::UpdateObjects { slide, objects }).collect();
    match commands.len() {
        0 => None,
        1 => commands.pop(),
        _ => Some(Command::Batch { label: commands[0].label(), commands }),
    }
}

fn rows_to_grow(p: &Presentation, only: Option<&SlideId>, fonts: &FontLibrary, before: impl Fn(&SlideId) -> Option<Vec<ShownFormula>>) -> Vec<(SlideId, Vec<SlideObject>)> {
    p.slides
        .iter()
        .filter(|s| only.is_none_or(|id| &s.id == id))
        .filter_map(|s| {
            let seen = before(&s.id);
            let grown = p.in_document(|| mk_model::grow_formula_rows_since(seen.as_deref(), &s.objects, |text, w| mk_render::measure_cell_text(&p.theme, text, w, fonts)));
            (!grown.is_empty()).then(|| (s.id.clone(), grown))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mk_core::Origin;
    use mk_model::{Frame, GroupObject, ObjectContent, ObjectId, TableCell, TableObject, TableRow};

    const LONG: &str = "длинный результат формулы в узком столбце таблицы";

    fn formula_table(formula: &str) -> SlideObject {
        let row = TableRow { height: 40.0, cells: vec![TableCell::new(formula)] };
        SlideObject::new(Frame::new(0.0, 0.0, 60.0, 40.0), ObjectContent::Table(TableObject::new(vec![60.0], vec![row])))
    }

    fn source_table(text: &str) -> SlideObject {
        let row = TableRow { height: 40.0, cells: vec![TableCell::new(text)] };
        SlideObject::new(Frame::new(0.0, 300.0, 800.0, 40.0), ObjectContent::Table(TableObject::new(vec![800.0], vec![row])))
    }

    fn row_height(ws: &Workspace, doc: &DocId, id: &ObjectId) -> f64 {
        ws.read(doc, |s| {
            let o = s.presentation().slides[0].objects.iter().find(|o| &o.id == id).unwrap().clone();
            let ObjectContent::Table(t) = o.content else { panic!() };
            t.rows[0].height
        })
        .unwrap()
    }

    fn set_cell(table: &SlideObject, text: &str) -> SlideObject {
        let mut o = table.clone();
        let ObjectContent::Table(t) = &mut o.content else { panic!() };
        t.rows[0].cells[0] = TableCell::new(text);
        o
    }

    fn set_row_height(table: &SlideObject, h: f64) -> SlideObject {
        let mut o = table.clone();
        let ObjectContent::Table(t) = &mut o.content else { panic!() };
        t.rows[0].height = h;
        o.frame.height = h;
        o
    }

    fn table_on_slide(ws: &Workspace, doc: &DocId, id: &ObjectId) -> SlideObject {
        ws.read(doc, |s| s.presentation().slides[0].objects.iter().find(|o| &o.id == id).unwrap().clone()).unwrap()
    }

    #[test]
    fn formula_rows_grow_to_the_shown_result_on_the_asked_slides() {
        let mut p = mk_themes::new_presentation(mk_themes::default_theme());
        let table = formula_table(&format!("=\"{LONG}\""));
        Arc::make_mut(&mut p.slides[0]).objects.push(table.clone());
        let fonts = FontLibrary::bundled_only();
        let slide = p.slides[0].id.clone();
        let grown = rows_to_grow(&p, None, &fonts, |_| None);
        assert_eq!(grown.len(), 1);
        assert_eq!(grown[0].0, slide);
        assert_eq!(grown[0].1[0].id, table.id);
        assert!(grown[0].1[0].frame.height > 80.0, "{}", grown[0].1[0].frame.height);
        assert!(rows_to_grow(&p, Some(&SlideId::random()), &fonts, |_| None).is_empty(), "только названный слайд");
    }

    #[test]
    fn formula_rows_on_several_slides_grow_in_one_step_and_groups_follow() {
        let mut p = mk_themes::new_presentation(mk_themes::default_theme());
        let group = SlideObject::new(Frame::new(0.0, 0.0, 60.0, 40.0), ObjectContent::Group(GroupObject { objects: vec![formula_table(&format!("=\"{LONG}\""))] }));
        Arc::make_mut(&mut p.slides[0]).objects.push(group.clone());
        let mut second = (*p.slides[0]).clone();
        second.id = SlideId::random();
        second.objects = vec![formula_table(&format!("=\"{LONG}\""))];
        p.slides.push(Arc::new(second));
        let fonts = FontLibrary::bundled_only();
        let cmd = command(&p, None, &fonts, |_| None).expect("есть что растить");
        assert!(matches!(&cmd, Command::Batch { commands, .. } if commands.len() == 2), "два слайда — один шаг отмены");
        let mut session = mk_core::Session::new(mk_model::Document { presentation: p, media: Default::default() });
        session.execute(cmd, &ExecOptions::new(Origin::User)).unwrap();
        let after = session.presentation().slides[0].objects.iter().find(|o| o.id == group.id).unwrap().clone();
        assert!(after.frame.height > 80.0, "рамка группы пересчитана: {}", after.frame.height);
        assert!(command(session.presentation(), None, &fonts, |_| None).is_none(), "выросшим расти нечему");
    }

    /// Окно: ручная высота ниже текста формулы держится после ввода в другую ячейку и после
    /// котировок без смены значения; новый результат (ввод в источник, котировки) строку растит.
    #[test]
    fn row_height_set_by_hand_survives_input_elsewhere_and_quotes_without_a_new_value() {
        let ws = Workspace::new();
        let seen = Arc::new(FormulaSeen::default());
        watch(&ws, seen.clone());
        let doc = ws.create_document(None);
        let fonts = FontLibrary::bundled_only();
        let user = ExecOptions::new(Origin::User);
        let slide = ws.read(&doc, |s| s.presentation().slides[0].id.clone()).unwrap();
        let formula = formula_table("=Таблица 2::A1");
        let source = source_table(LONG);
        let other = source_table("коротко");
        ws.execute(&doc, Command::InsertObjects { slide: slide.clone(), objects: vec![formula.clone(), source.clone(), other.clone()], index: None }, &user).unwrap();
        assert!(grow(&ws, &seen, &fonts, &doc, Some(&slide), &user).unwrap(), "новая формула растёт");
        assert!(row_height(&ws, &doc, &formula.id) > 60.0);

        // Высота вручную ниже текста.
        let shrunk = set_row_height(&table_on_slide(&ws, &doc, &formula.id), 30.0);
        ws.execute(&doc, Command::UpdateObjects { slide: slide.clone(), objects: vec![shrunk] }, &user).unwrap();

        // Ввод в другую ячейку слайда — тем же шагом, что рост.
        let typing = ExecOptions::new(Origin::User).coalesce("cell:other".to_string());
        ws.execute(&doc, Command::UpdateObjects { slide: slide.clone(), objects: vec![set_cell(&other, "другое")] }, &typing).unwrap();
        assert!(!grow(&ws, &seen, &fonts, &doc, Some(&slide), &typing).unwrap());
        assert_eq!(row_height(&ws, &doc, &formula.id), 30.0, "ввод в другую ячейку");

        // Котировки пришли, значение то же.
        let quotes = ExecOptions::new(Origin::User).coalesce("formula-data".to_string());
        assert!(!grow(&ws, &seen, &fonts, &doc, None, &quotes).unwrap());
        assert_eq!(row_height(&ws, &doc, &formula.id), 30.0, "котировки без нового значения");

        // Ввод в источник меняет результат — строка растёт.
        let typing = ExecOptions::new(Origin::User).coalesce("cell:source".to_string());
        ws.execute(&doc, Command::UpdateObjects { slide: slide.clone(), objects: vec![set_cell(&table_on_slide(&ws, &doc, &source.id), &format!("{LONG}, другой"))] }, &typing).unwrap();
        assert!(grow(&ws, &seen, &fonts, &doc, Some(&slide), &typing).unwrap());
        assert!(row_height(&ws, &doc, &formula.id) > 60.0, "новый результат растит строку");
    }

    /// Показанное изменилось без правки документа (как при котировках) — строка растёт.
    #[test]
    fn quotes_grow_only_formulas_whose_shown_value_changed() {
        let ws = Workspace::new();
        let seen = FormulaSeen::default();
        let doc = ws.create_document(None);
        let fonts = FontLibrary::bundled_only();
        let user = ExecOptions::new(Origin::User);
        let slide = ws.read(&doc, |s| s.presentation().slides[0].id.clone()).unwrap();
        let formula = formula_table("=Таблица 2::A1");
        let source = source_table("коротко");
        ws.execute(&doc, Command::InsertObjects { slide: slide.clone(), objects: vec![formula.clone(), source.clone()], index: None }, &user).unwrap();
        // Запомнили «коротко», а показывать стало длинное (за `watch` здесь никто не следит).
        ws.read(&doc, |s| seen.remember(&doc, s.presentation(), None, &[])).unwrap();
        ws.execute(&doc, Command::UpdateObjects { slide: slide.clone(), objects: vec![set_cell(&source, LONG)] }, &user).unwrap();
        assert!(grow(&ws, &seen, &fonts, &doc, None, &user).unwrap());
        assert!(row_height(&ws, &doc, &formula.id) > 60.0);
    }

    fn remembered(seen: &FormulaSeen, doc: &DocId) -> Option<Vec<SlideId>> {
        seen.0.lock().unwrap().get(doc).map(|m| m.keys().cloned().collect())
    }

    #[test]
    fn memory_forgets_deleted_slides_and_closed_documents() {
        let ws = Workspace::new();
        let seen = Arc::new(FormulaSeen::default());
        watch(&ws, seen.clone());
        let doc = ws.create_document(None);
        let user = ExecOptions::new(Origin::User);
        let first = ws.read(&doc, |s| s.presentation().slides[0].id.clone()).unwrap();
        assert_eq!(remembered(&seen, &doc), Some(vec![first.clone()]), "запомнено сразу при открытии — котировкам есть с чем сравнить");
        let second = ws.execute(&doc, Command::InsertSlide { index: None, layout: mk_themes::layout_ids::BLANK.into() }, &user).unwrap().created_slides[0].clone();
        ws.execute(&doc, Command::InsertObjects { slide: second.clone(), objects: vec![formula_table("=1+1")], index: None }, &user).unwrap();
        assert_eq!(seen.get(&doc, &second).map(|f| f.len()), Some(1), "формула второго слайда запомнена");
        ws.execute(&doc, Command::DeleteSlides { slides: vec![second.clone()] }, &user).unwrap();
        assert!(seen.get(&doc, &second).is_none(), "удалённый слайд забыт");
        assert_eq!(remembered(&seen, &doc), Some(vec![first]));
        ws.close(&doc).unwrap();
        assert!(remembered(&seen, &doc).is_none(), "закрытый документ забыт");
    }

    /// Отмена шага роста после котировок возвращает высоту; следующие котировки без нового
    /// значения строку не растят — текст обрезан, пока результат снова не изменится.
    #[test]
    fn undoing_growth_after_quotes_brings_the_row_back_until_the_result_changes() {
        let ws = Workspace::new();
        let seen = Arc::new(FormulaSeen::default());
        watch(&ws, seen.clone());
        let doc = ws.create_document(None);
        let fonts = FontLibrary::bundled_only();
        let user = ExecOptions::new(Origin::User);
        let quotes = ExecOptions::new(Origin::User).coalesce("formula-data".to_string());
        let slide = ws.read(&doc, |s| s.presentation().slides[0].id.clone()).unwrap();
        let formula = formula_table("=Таблица 2::A1");
        let source = source_table("коротко");
        ws.execute(&doc, Command::InsertObjects { slide: slide.clone(), objects: vec![formula.clone(), source.clone()], index: None }, &user).unwrap();
        // Результат стал длинным, а память видела короткий — как при приходе котировок.
        let short = ws.read(&doc, |s| s.presentation().clone()).unwrap();
        ws.execute(&doc, Command::UpdateObjects { slide: slide.clone(), objects: vec![set_cell(&source, LONG)] }, &user).unwrap();
        seen.remember(&doc, &short, None, &[]);
        assert!(grow(&ws, &seen, &fonts, &doc, None, &quotes).unwrap());
        assert!(row_height(&ws, &doc, &formula.id) > 60.0);
        assert!(ws.undo(&doc, Origin::User).unwrap().is_some());
        assert_eq!(row_height(&ws, &doc, &formula.id), 40.0, "отмена роста возвращает строку");
        assert!(!grow(&ws, &seen, &fonts, &doc, None, &quotes).unwrap(), "котировки без нового значения не растят");
        assert_eq!(row_height(&ws, &doc, &formula.id), 40.0);
    }
}
