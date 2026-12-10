use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{BuildId, ChartKind, ChartObject, Color, Direction, ObjectId, TableObject, TextContent};

/// Эффект перехода между слайдами.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TransitionEffect {
    /// Растворение.
    Dissolve,
    /// Новый слайд сдвигает старый.
    Push { direction: Direction },
    /// Новый слайд наезжает поверх старого.
    MoveIn { direction: Direction },
    /// Старый слайд уезжает, открывая новый.
    Reveal { direction: Direction },
    /// Шторка.
    Wipe { direction: Direction },
    /// Через цвет (обычно чёрный).
    FadeThroughColor { color: Color },
    /// «Масштаб»: слайды увеличиваются или уменьшаются в сторону `motion`, как у Keynote 14
    /// («Вверх» по умолчанию). `bounce` — «Отскок», у нового перехода выключен.
    /// В файлах без полей — прежний вид (`ZoomMotion::LEGACY`).
    Zoom {
        #[serde(default = "zoom_motion_legacy")]
        motion: ZoomMotion,
        #[serde(default)]
        bounce: bool,
    },
    /// «Куб»: слайды — грани куба, он поворачивается в сторону `direction`.
    /// `bounce` — флажок «Отскок»: куб проскакивает и возвращается. Новый переход
    /// получает его включённым, как у Keynote 14; в файлах без поля — выключен (прежний вид).
    Cube {
        direction: Direction,
        #[serde(default)]
        bounce: bool,
    },
    /// «Зеркально»: слайд переворачивается, как карточка; на обороте новый.
    /// `bounce` — «Отскок», как у «Куба».
    Flip {
        direction: Direction,
        #[serde(default)]
        bounce: bool,
    },
    /// «Диафрагма»: круг из середины. «Наружу» (по умолчанию у Keynote 14) — новый слайд
    /// раскрывается кругом; `inward` — «Внутрь»: старый слайд сжимается кругом к середине.
    Iris {
        #[serde(default)]
        inward: bool,
    },
    /// «Качели»: новый слайд опускается сверху на петлях у верхнего края и качается.
    Swing,
    /// «Вращение»: новый слайд поворачивается в плоскости экрана на петле в углу `direction`
    /// и ложится поверх старого (видео K102).
    Revolve { direction: RevolveCorner },
    /// «Падение»: старый слайд падает вперёд на петле у нижнего края.
    Fall,
    /// «Сброс»: новый слайд падает сверху и подпрыгивает.
    Drop,
    /// «Кружение»: старый слайд уходит, вращаясь и уменьшаясь; новый приходит так же.
    Twirl,
    /// «Переключение»: слайды расходятся в стороны и меняются местами.
    Switch,
    /// «Смена»: как «Переключение», с поворотом в глубину.
    Swap,
    /// «Бельевая верёвка»: слайды висят на верёвке над экраном; старый уезжает в сторону `direction`,
    /// раскачиваясь, новый приезжает следом и качается до остановки (видео K101).
    /// У Keynote 14 — «Справа налево» (по умолчанию, `left`) и «Слева направо» (`right`).
    Clothesline { direction: Direction },
    /// «Капля»: новый слайд проступает из середины кругами, как от капли на воде (видео K101).
    Droplet,
    /// «Конфетти»: старый слайд рассыпается на конфетти. «Невесомость» (по умолчанию) — кусочки
    /// разлетаются; `gravity` — «Гравитация»: падают вниз (видео K101).
    Confetti {
        #[serde(default)]
        gravity: bool,
    },
    /// «Сетка»: старый слайд уменьшается в клетку сетки, сетка едет в сторону `direction`,
    /// новый слайд из соседней клетки растёт на весь экран (видео K101).
    /// У Keynote 14 «Слева» (по умолчанию) — новый приходит слева, содержимое едет вправо (`right`).
    Grid { direction: Direction },
    /// «Жалюзи»: слайд режется на 7 полос, полосы старого поворачиваются ребром, за ними разворачиваются полосы нового (видео K105).
    /// `left`/`right` — вертикальные полосы, `up`/`down` — горизонтальные; у Keynote 14 по умолчанию «Справа налево» (`left`).
    Blinds { direction: Direction },
    /// «Кручение»: слайд скручивается лентой вокруг горизонтальной оси, на обороте — новый (видео K105).
    /// У Keynote 14 «Слева направо» (по умолчанию, `right`) и «Справа налево» (`left`).
    /// `tilt` — ползунок «Наклон», от 1 до 10, у Keynote 14 по умолчанию 3,3 (K106).
    Twist {
        direction: Direction,
        #[serde(default = "twist_tilt_default")]
        tilt: f64,
    },
    /// «Двери»: половины старого слайда распахиваются на петлях у краёв, новый выезжает из глубины (видео K105).
    Doors,
    /// «Перелистывание»: угол старого слайда загибается и страница уходит по диагонали, под ней новый (видео K105).
    /// У Keynote 14 по умолчанию «Справа налево» (`left`): загибается нижний правый угол.
    PageFlip { direction: Direction },
    /// «Дверь-вертушка»: слайды — стены, сходящиеся углом; угол проходит через экран, новый слайд в конце покачивается (видео K108).
    /// У Keynote 14 «Справа налево» (по умолчанию, `left`): новый приходит слева; «Слева направо» (`right`) — справа.
    /// `bounce` — флажок «Отскок» (у Keynote 14 включён): створка проскакивает и возвращается; файлы без поля — с отскоком, как было.
    RevolvingDoor {
        direction: Direction,
        #[serde(default = "with_bounce")]
        bounce: bool,
    },
    /// «Зеркальное отображение»: половина слайда складывается по средней линии и ложится на другую, на обороте — новый (видео K108).
    /// `direction` — куда складывается половина; у Keynote 14 по умолчанию «Сверху вниз» (`down`).
    Flop { direction: Direction },
    /// «Отражение»: взгляд изнутри коробки — стены со слайдами поворачиваются, внизу их отражение (видео K108).
    /// У Keynote 14 «Слева» (по умолчанию, `left`) — новая стена приходит слева; «Справа» (`right`).
    Reflection { direction: Direction },
    /// «Со свистом»: новый слайд прилетает издалека, кувыркаясь, с тенью на полу; старый стоит (видео K108).
    Swoosh { direction: SwooshFrom },
    /// «Мозаика»: слайд разбивается на сетку 8×5 плиток, которые волной в сторону `direction` переворачиваются на 180° на новый слайд (замер Keynote 14.5).
    /// У Keynote 14.5 по умолчанию «Справа налево» (`left`), 1 с.
    Mosaic { direction: Direction },
    /// «Цветовые плоскости»: слайд расщепляется на три аддитивные RGB-плоскости, которые с отъездом и наездом поворачиваются на 180° в сторону `direction` (замер Keynote 14.5).
    /// У Keynote 14.5 по умолчанию «Слева направо» (`right`), 1 с.
    ColorPlanes { direction: Direction },
    /// «Выцветание и перемещение»: старый гаснет, сдвигаясь в сторону `direction`; новый приходит следом.
    FadeAndMove { direction: Direction },
    /// «Волшебный сдвиг»: общие объекты двух слайдов плавно едут из старого положения
    /// в новое (размер, поворот, вид). `fade_unmatched` — «Несопоставленные объекты гаснут»:
    /// объекты без пары плавно гаснут и проявляются; выключено — меняются сразу.
    /// `matching` — «Сопоставление»: объектов, слов или символов (у слов и символов
    /// одинаковые слова или буквы текста едут на новые места, остальные тают).
    MagicMove {
        #[serde(default = "fade_unmatched_default")]
        fade_unmatched: bool,
        #[serde(default, skip_serializing_if = "TextUnit::is_object")]
        #[ts(as = "Option<TextUnit>", optional)]
        matching: TextUnit,
    },
}

impl TransitionEffect {
    /// Длительность нового перехода у Keynote 14 — своя у каждого эффекта (замер K100).
    /// Ту же таблицу берёт редактор: app/src/editor/logic/fixtures/transitionDurations.json.
    /// У «Волшебного сдвига» Keynote поле не отдал — общая 1 с.
    pub fn keynote_default_ms(&self) -> u32 {
        match self {
            Self::Zoom { .. } => 500,
            Self::Push { .. } | Self::Iris { .. } | Self::Reveal { .. } | Self::Wipe { .. } => 750,
            Self::Switch | Self::Revolve { .. } | Self::Fall | Self::MagicMove { .. } | Self::Droplet | Self::Grid { .. } | Self::Blinds { .. } | Self::PageFlip { .. } | Self::Flop { .. } | Self::Swoosh { .. } | Self::Mosaic { .. } | Self::ColorPlanes { .. } => 1000,
            Self::FadeAndMove { .. }
            | Self::Dissolve
            | Self::FadeThroughColor { .. }
            | Self::Drop
            | Self::Swap
            | Self::MoveIn { .. }
            | Self::Flip { .. }
            | Self::Twirl
            | Self::Cube { .. }
            | Self::Confetti { .. }
            | Self::Twist { .. }
            | Self::Doors
            | Self::Reflection { .. } => 1500,
            Self::Swing | Self::RevolvingDoor { .. } => 2000,
            Self::Clothesline { .. } => 3000,
        }
    }
}

/// «Наклон» нового «Кручения» у Keynote 14 (K106).
pub const TWIST_TILT_DEFAULT: f64 = 3.3;
/// Пределы ползунка «Наклон» у Keynote 14 (K106).
pub const TWIST_TILT_RANGE: (f64, f64) = (1.0, 10.0);

fn twist_tilt_default() -> f64 {
    TWIST_TILT_DEFAULT
}

fn fade_unmatched_default() -> bool {
    true
}

/// Направление «Вращения» в Keynote 14 — угол с петлёй: «Сверху слева» (по умолчанию),
/// «Сверху справа», «Снизу слева», «Снизу справа» (K102). Старые файлы хранили сторону;
/// она читается как ближайший угол.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RevolveCorner {
    #[default]
    #[serde(alias = "left")]
    TopLeft,
    #[serde(alias = "right")]
    TopRight,
    #[serde(alias = "up")]
    BottomLeft,
    #[serde(alias = "down")]
    BottomRight,
}

/// «Со свистом» в Keynote 14: откуда прилетает новый слайд — «Слева» (по умолчанию), «По центру», «Справа» (K108).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SwooshFrom {
    #[default]
    Left,
    Center,
    Right,
}

/// Направление «Масштаба» в Keynote 14: «Вверх», «Вниз», «Внутрь», «Наружу».
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ZoomMotion {
    #[default]
    Up,
    Down,
    In,
    Out,
}

impl ZoomMotion {
    /// Вид «Масштаба» в файлах до направлений: старый слайд приближается и тает.
    pub const LEGACY: ZoomMotion = ZoomMotion::In;
}

fn zoom_motion_legacy() -> ZoomMotion {
    ZoomMotion::LEGACY
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TransitionTrigger {
    OnClick,
    Automatic { delay_ms: u32 },
}

/// Переход к этому слайду.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    pub effect: TransitionEffect,
    pub duration_ms: u32,
    pub trigger: TransitionTrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BuildPhase {
    /// Появление.
    In,
    /// Исчезновение.
    Out,
    /// Действие: объект на месте двигается, вращается, меняет размер или прозрачность.
    Action,
}

/// Ускорение действия: как скорость меняется от начала к концу.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Acceleration {
    /// Ровно, без разгона.
    None,
    /// Плавный разгон.
    EaseIn,
    /// Плавная остановка.
    EaseOut,
    /// Плавный разгон и остановка.
    #[default]
    EaseInOut,
}

/// Точка пути перемещения: смещение от положения объекта в начале действия.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PathPoint {
    pub x: f64,
    pub y: f64,
}

/// Эффекты акцента: объект привлекает внимание и возвращается в прежнее состояние.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Emphasis {
    /// Мигание.
    Blink,
    /// Отскок.
    Bounce,
    /// Зеркально.
    Flip,
    /// Сдвиг.
    Jiggle,
    /// Расширение.
    Pop,
    /// Импульсный.
    Pulse,
}

/// Направление «Прорисовки линии» (как в Keynote 14.5):
/// на линиях и открытых путях — от начала к концу, от конца к началу или от середины к концам;
/// на замкнутых фигурах — по часовой или против часовой стрелки.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LineDrawDirection {
    /// «От начала к концу» (по умолчанию для линий и открытых путей).
    #[default]
    StartToEnd,
    /// «От конца к началу».
    EndToStart,
    /// «От середины к концам».
    FromCenter,
    /// «По часовой стрелке» (по умолчанию для замкнутых фигур).
    Clockwise,
    /// «Против часовой стрелки».
    CounterClockwise,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BuildEffect {
    Appear,
    Dissolve,
    /// «Смещение внутрь»: въезжает из-за края слайда; `bounce` — «Отскок»: проскакивает
    /// место и возвращается. Новая сборка — с ним, как у Keynote 14; в файлах без поля — без него.
    MoveIn {
        direction: Direction,
        #[serde(default)]
        bounce: bool,
    },
    Wipe { direction: Direction },
    Scale,
    /// «Расширение»: вырастает из точки, чуть перерастает свой размер и садится.
    Expand,
    /// «Сброс»: падает сверху из-за края слайда и подскакивает.
    Drop,
    /// «Кружение»: вылетает из точки, делая оборот.
    Twirl,
    /// «Выцветание и масштаб»: проявляется, уменьшаясь до своего размера.
    FadeAndScale,
    /// «Диафрагма»: раскрывается кругом из середины.
    Iris,
    /// «Вращение»: поворачивается на место вокруг левого нижнего угла.
    Pivot,
    /// «Размывание»: проявляется из размытого.
    Blur,
    /// «Отскок»: подпрыгивает снизу, перелетает место и садится.
    BounceIn,
    /// «Выцветание и перемещение»: проявляется, немного сдвигаясь в сторону `direction`.
    FadeAndMove { direction: Direction },
    /// «Кручение»: проявляется, крутясь вокруг вертикальной оси.
    Spin,
    /// «Занос»: въезжает из-за края в сторону `direction` с наклоном и проскакивает место.
    Skid { direction: Direction },
    /// «Компрессия»: разжимается по высоте.
    Compress,
    /// «Сдавливание»: падает сплющенным и пружинит.
    Squish,
    /// «Вспышка»: мигает ярким светом и остаётся.
    Flash,
    /// «Дрейф и масштабирование»: подплывает в сторону `direction`, вырастая.
    DriftAndScale { direction: Direction },
    /// «Прилет»: прилетает издалека с той стороны, откуда движется (`direction`), — крошечный
    /// и бледный, растёт и садится на место. Текст летит по буквам: при полёте слева
    /// первой садится последняя буква (замер Keynote).
    FlyIn {
        #[serde(default = "Direction::right")]
        direction: Direction,
    },
    /// «Со свистом»: вылетает из точки повёрнутым почти поперёк, дугой проходит дальше
    /// места в сторону `direction`, разворачивается, вырастает и садится (замер Keynote).
    Swoosh {
        #[serde(default = "Direction::right")]
        direction: Direction,
    },
    /// «Масштаб (крупно)»: из огромного и прозрачного уменьшается до своего размера.
    ScaleBig,
    /// «По кругу»: буквы текста (все разом) кружат вокруг его центра и садятся на место;
    /// другой объект кружит вокруг своего центра (замер Keynote).
    Orbital,
    /// «Дрейф»: проплывает через слайд в сторону `direction` — из-за края, замедляясь у
    /// места, и дальше, тая. После сборки объект скрыт до конца слайда (замер Keynote).
    Drift {
        #[serde(default = "Direction::right")]
        direction: Direction,
    },
    /// «Клавиатура»: буквы по одной впрыгивают на место, как нажатые клавиши. `order` —
    /// «Вперед» (с первой буквы) или «Назад» (с последней); `cursor` — флажок «Курсор»
    /// (у Keynote включён): за последней набранной буквой стоит текстовый курсор.
    Keyboard {
        #[serde(default)]
        order: TextOrder,
        #[serde(default = "with_cursor")]
        cursor: bool,
    },
    /// «Мерцание»: буквы проявляются вразнобой, подрагивая.
    Shimmer,
    /// «Сверкание»: текст проявляется за искрящейся кромкой, идущей в сторону `direction`
    /// (у Keynote по умолчанию «Слева направо»).
    Sparkle {
        #[serde(default = "Direction::right")]
        direction: Direction,
    },
    /// «Жалюзи»: объект проявляется вертикальными (при `direction` вверх или вниз —
    /// горизонтальными) полосами, каждая поворачивается к зрителю вокруг своей оси;
    /// у Keynote по умолчанию «Справа налево» (замер K80).
    Blinds {
        #[serde(default = "Direction::left")]
        direction: Direction,
    },
    /// «Зеркально»: объект появляется обратной (зеркальной) стороной и переворачивается
    /// к зрителю вокруг оси поперёк `direction`; `bounce` — флажок «Отскок» (у Keynote
    /// включён): после поворота объект затухающе покачивается (замер K80).
    Mirror {
        #[serde(default = "Direction::right")]
        direction: Direction,
        #[serde(default = "with_bounce")]
        bounce: bool,
    },
    /// «Куб»: объект — грань куба, которая поворачивается к зрителю из-за угла
    /// в сторону `direction`, проявляясь; `bounce` — «Отскок» (у Keynote включён):
    /// грань проскакивает и возвращается (замер K80).
    Cube {
        #[serde(default = "Direction::right")]
        direction: Direction,
        #[serde(default = "with_bounce")]
        bounce: bool,
    },
    /// «Кручение и масштабирование»: проявляется, крутясь в плоскости слайда и уменьшаясь
    /// до своего размера; `clockwise` — «По часовой стрелке» (у Keynote по умолчанию).
    /// Текст — по буквам (замер K69).
    SpinAndScale {
        #[serde(default = "with_clockwise")]
        clockwise: bool,
    },
    /// «Прорисовка линии» (Keynote 14.5: `LineDraw` / `LineDrawForLine`):
    /// линия, путь пера или контур фигуры постепенно рисуется по пути (в разборке — стирается).
    /// `include_endpoints` («Включить концы», по умолчанию `true`) — наконечник движется
    /// вместе с рисуемым концом линии; при `false` появляется в конце.
    LineDraw {
        #[serde(default)]
        direction: LineDrawDirection,
        #[serde(default = "with_endpoints")]
        include_endpoints: bool,
        #[serde(default)]
        acceleration: Acceleration,
    },
    /// Действие «Перемещение»: по пути через `points`, последняя точка — конец.
    /// `curved` — плавная кривая через точки, иначе ломаная.
    /// `align_to_path` — «Выровнять по траектории»: объект поворачивается по ходу пути.
    Move {
        points: Vec<PathPoint>,
        #[serde(default)]
        curved: bool,
        #[serde(default)]
        align_to_path: bool,
        #[serde(default)]
        acceleration: Acceleration,
    },
    /// Действие «Вращение» на `degrees` (больше нуля — по часовой).
    Rotate {
        degrees: f64,
        #[serde(default)]
        acceleration: Acceleration,
    },
    /// Действие «Масштаб»: размер в процентах от исходного.
    Resize {
        percent: f64,
        #[serde(default)]
        acceleration: Acceleration,
    },
    /// Действие «Прозрачность»: итоговая непрозрачность 0..1.
    Opacity {
        opacity: f64,
        #[serde(default)]
        acceleration: Acceleration,
    },
    /// Действие-акцент.
    Emphasis { kind: Emphasis },
    /// Сборка фильма «Начать фильм» (как в Keynote 14, фаза `In`): запускает ролик, не скрывая его заранее.
    StartMovie,
    /// Разборка фильма «Остановить фильм» (как в Keynote 14, фаза `Out`): останавливает ролик, не скрывая его.
    StopMovie,
    /// Сборка аудио «Запустить аудио» (как в Keynote 14, фаза `In`).
    StartAudio,
    /// Разборка аудио «Остановить аудио» (как в Keynote 14, фаза `Out`).
    StopAudio,
}

impl BuildEffect {
    /// Эффект действия (а не появления или исчезновения).
    pub fn is_action(&self) -> bool {
        matches!(self, Self::Move { .. } | Self::Rotate { .. } | Self::Resize { .. } | Self::Opacity { .. } | Self::Emphasis { .. })
    }

    /// Сборка запуска или остановки фильма/аудио (мгновенная, не скрывает объект).
    pub fn is_media_playback(&self) -> bool {
        matches!(self, Self::StartMovie | Self::StopMovie | Self::StartAudio | Self::StopAudio)
    }

    /// Допустимая фаза для медиа-сборки (`None` — обычный эффект).
    pub fn media_phase(&self) -> Option<BuildPhase> {
        match self {
            Self::StartMovie | Self::StartAudio => Some(BuildPhase::In),
            Self::StopMovie | Self::StopAudio => Some(BuildPhase::Out),
            _ => None,
        }
    }

    /// Эффект только для фильма.
    pub fn is_video_only(&self) -> bool {
        matches!(self, Self::StartMovie | Self::StopMovie)
    }

    /// Эффект только для аудио.
    pub fn is_audio_only(&self) -> bool {
        matches!(self, Self::StartAudio | Self::StopAudio)
    }

    /// Эффект только для линий, путей пера и фигур («Прорисовка линии», как в Keynote 14.5).
    pub fn is_line_draw_only(&self) -> bool {
        matches!(self, Self::LineDraw { .. })
    }

    /// Эффект, который у Keynote всегда идёт по буквам: своей подачи текста у него нет.
    pub fn text_unit(&self) -> Option<TextUnit> {
        matches!(self, Self::Keyboard { .. } | Self::Shimmer | Self::Sparkle { .. } | Self::FlyIn { .. } | Self::Orbital | Self::SpinAndScale { .. }).then_some(TextUnit::Character)
    }

    /// Есть ли у Keynote выбор «Анимация текста». Нет — у эффектов по буквам, «Жалюзи» и «Прорисовки линии».
    pub fn has_text_animation_choice(&self) -> bool {
        self.text_unit().is_none() && !matches!(self, Self::Blinds { .. } | Self::LineDraw { .. })
    }

    /// Эффект только для объекта с текстом: у Keynote в списке других объектов его нет.
    pub fn text_only(&self) -> bool {
        matches!(self, Self::Keyboard { .. } | Self::Shimmer | Self::Sparkle { .. })
    }

    /// Длительность новой сборки у Keynote 14 — своя у каждого эффекта (кадры s64, замер K100);
    /// у действий, медиа и эффектов, которых нет в списке Keynote, — общая (None).
    /// Ту же таблицу берёт редактор: app/src/editor/logic/fixtures/buildDurations.json.
    pub fn keynote_default_ms(&self) -> Option<u32> {
        Some(match self {
            Self::Scale { .. } | Self::Expand { .. } => 750,
            Self::Dissolve { .. }
            | Self::MoveIn { .. }
            | Self::Wipe { .. }
            | Self::Drop { .. }
            | Self::Twirl { .. }
            | Self::Iris { .. }
            | Self::Pivot { .. }
            | Self::FadeAndMove { .. }
            | Self::Compress { .. }
            | Self::FlyIn { .. }
            | Self::Swoosh { .. }
            | Self::ScaleBig { .. }
            | Self::Orbital { .. }
            | Self::Blinds { .. }
            | Self::Cube { .. } => 1000,
            Self::Skid { .. } => 1250,
            Self::Blur { .. } | Self::Spin { .. } | Self::Squish { .. } | Self::Shimmer { .. } | Self::Mirror { .. } => 1500,
            Self::Sparkle { .. } | Self::LineDraw { .. } => 2000,
            Self::FadeAndScale { .. } | Self::SpinAndScale { .. } => 2500,
            Self::Keyboard { .. } | Self::DriftAndScale { .. } => 3000,
            Self::Drift { .. } => 4000,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BuildTrigger {
    OnClick,
    WithPrevious,
    AfterPrevious { delay_ms: u32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BuildDelivery {
    #[default]
    AllAtOnce,
    /// Текст появляется по абзацам («По пункту»).
    ByParagraph,
    /// Пункт появляется вместе со своими подпунктами («По пункту с группами»).
    ByParagraphGroup,
    /// «По выделенному пункту»: по абзацам, прежние пункты гаснут, когда появляется следующий.
    ByHighlightedParagraph,
    /// Таблица появляется по строкам.
    ByRow,
    /// Таблица появляется по столбцам.
    ByColumn,
    /// Таблица появляется по ячейкам, слева направо и сверху вниз.
    ByCell,
    /// Диаграмма: «Сначала фон» — оси, сетка и подписи, затем все данные.
    BackgroundFirst,
    /// Диаграмма: «По сериям» — фон, затем серия за серией.
    BySeries,
    /// Диаграмма: «По наборам» — фон, затем набор (категория) за набором.
    ByCategory,
    /// Диаграмма: «По элементу в серии» — фон, затем элементы серии по одному, серия за серией.
    BySeriesElement,
    /// Диаграмма: «По элементу в наборе» — фон, затем элементы набора по одному, набор за набором.
    ByCategoryElement,
    /// Круговая и кольцевая: «По сегментам» — доля за долей.
    BySegment,
}

impl BuildDelivery {
    pub fn is_by_paragraph(self) -> bool {
        matches!(self, Self::ByParagraph | Self::ByParagraphGroup | Self::ByHighlightedParagraph)
    }

    pub fn is_by_table(self) -> bool {
        matches!(self, Self::ByRow | Self::ByColumn | Self::ByCell)
    }

    pub fn is_by_chart(self) -> bool {
        matches!(self, Self::BackgroundFirst | Self::BySeries | Self::ByCategory | Self::BySeriesElement | Self::ByCategoryElement | Self::BySegment)
    }

    /// Список «Подача» Keynote у диаграммы этого вида (замер s58).
    pub fn chart_options(kind: ChartKind) -> Vec<Self> {
        if kind.round() {
            vec![Self::AllAtOnce, Self::BySegment]
        } else {
            vec![Self::AllAtOnce, Self::BackgroundFirst, Self::BySeries, Self::ByCategory, Self::BySeriesElement, Self::ByCategoryElement]
        }
    }
}

/// «Анимировать с N по M»: номера шагов (пунктов или групп) с 1, включительно.
/// Пункты вне диапазона видны всё время.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ParagraphRange {
    pub first: u32,
    pub last: u32,
}

/// Порядок букв у «Клавиатуры»: «Вперед» — с первой, «Назад» — с последней.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TextOrder {
    #[default]
    Forward,
    Backward,
}

fn with_bounce() -> bool {
    true
}

fn with_clockwise() -> bool {
    true
}

fn with_cursor() -> bool {
    true
}

fn with_endpoints() -> bool {
    true
}

/// «Анимация текста» в Keynote: текст появляется целиком, по словам или по буквам.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TextUnit {
    #[default]
    Object,
    Word,
    Character,
}

impl TextUnit {
    pub fn is_object(&self) -> bool {
        *self == TextUnit::Object
    }
}

/// Подача текста по словам или буквам: единица и пауза между их началами.
/// Без паузы единицы равномерно укладываются в длительность сборки.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextAnimation {
    pub unit: TextUnit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub delay_ms: Option<u32>,
}

/// Расписание единиц текста внутри сборки, мс.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitTiming {
    /// Между началами соседних единиц.
    pub stagger_ms: u32,
    /// Длительность одной единицы.
    pub unit_ms: u32,
    /// От начала первой до конца последней.
    pub total_ms: u32,
}

impl TextAnimation {
    /// Расписание `units` единиц для сборки длительностью `duration_ms`: с паузой —
    /// каждая единица играет всю длительность и начинается через паузу после
    /// предыдущей; без паузы — каждая играет половину, и все укладываются в длительность.
    pub fn timing(&self, duration_ms: u32, units: u32) -> UnitTiming {
        let gaps = units.saturating_sub(1);
        match self.delay_ms {
            Some(d) => UnitTiming { stagger_ms: d, unit_ms: duration_ms, total_ms: duration_ms + gaps * d },
            None => {
                let unit_ms = if gaps == 0 { duration_ms } else { duration_ms / 2 };
                let stagger_ms = if gaps == 0 { 0 } else { (duration_ms - unit_ms) / gaps };
                UnitTiming { stagger_ms, unit_ms, total_ms: duration_ms }
            }
        }
    }
}

/// Шаг появления/исчезновения объекта. Порядок шагов — порядок в `Slide::builds`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    pub id: BuildId,
    pub object: ObjectId,
    pub phase: BuildPhase,
    pub effect: BuildEffect,
    pub trigger: BuildTrigger,
    pub duration_ms: u32,
    #[serde(default)]
    pub delivery: BuildDelivery,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub range: Option<ParagraphRange>,
    /// «Анимация текста»: по словам или по буквам. Нет — текст целиком.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text_animation: Option<TextAnimation>,
}

impl Build {
    /// Подача текста на показе: у текстовых эффектов — всегда по буквам, у остальных — заданная.
    pub fn effective_text_animation(&self) -> Option<TextAnimation> {
        if self.phase == BuildPhase::Action {
            return None;
        }
        match self.effect.text_unit() {
            Some(unit) => Some(TextAnimation { unit, delay_ms: self.text_animation.and_then(|t| t.delay_ms) }),
            None if !self.effect.has_text_animation_choice() => None,
            None => self.text_animation.filter(|t| t.unit != TextUnit::Object),
        }
    }

    /// Шаги появления таблицы по строкам, столбцам или ячейкам: ячейки каждого
    /// шага как (строка, столбец) их левого верхнего угла. Объединённая ячейка
    /// идёт со своей первой строкой и первым столбцом. Диапазон — шаги с N по M.
    /// Пусто — таблица целиком.
    pub fn table_steps(&self, table: &TableObject) -> Vec<Vec<[u32; 2]>> {
        if self.phase == BuildPhase::Action || !self.delivery.is_by_table() {
            return Vec::new();
        }
        let cells = table.cell_origins();
        let mut steps: Vec<Vec<[u32; 2]>> = match self.delivery {
            BuildDelivery::ByRow => (0..table.rows.len() as u32).map(|r| cells.iter().copied().filter(|c| c[0] == r).collect()).collect(),
            BuildDelivery::ByColumn => (0..table.columns.len() as u32).map(|k| cells.iter().copied().filter(|c| c[1] == k).collect()).collect(),
            _ => cells.iter().map(|c| vec![*c]).collect(),
        };
        steps.retain(|s| !s.is_empty());
        if let Some(r) = self.range {
            let first = r.first.max(1) as usize - 1;
            let last = (r.last as usize).min(steps.len());
            steps = if first < last { steps.drain(first..last).collect() } else { Vec::new() };
        }
        steps
    }

    /// Шаги появления диаграммы по частям: ключи частей каждого шага — `bg` фон (оси, сетка, подписи, легенда),
    /// `sNcK` элемент серии N в наборе K (столбик, точка, доля с подписью), `sN-` часть серии без набора (линия,
    /// область, линия тренда) — она приходит с первым элементом своей серии. Пустые значения частей не дают.
    /// Пусто — диаграмма целиком.
    pub fn chart_steps(&self, chart: &ChartObject) -> Vec<Vec<String>> {
        if self.phase == BuildPhase::Action || self.delivery == BuildDelivery::AllAtOnce || !BuildDelivery::chart_options(chart.kind).contains(&self.delivery) {
            return Vec::new();
        }
        let series = if chart.kind.round() { chart.series.len().min(1) } else { chart.series.len() };
        let sets = chart.series.iter().map(|s| s.values.len()).max().unwrap_or(0).max(if chart.kind.xy() { 0 } else { chart.categories.len() });
        // У круговой доля без значения или с нулём не рисуется — и шага не даёт.
        let round = chart.kind.round();
        let present = |s: usize, k: usize| chart.series[s].values.get(k).copied().flatten().is_some_and(|v| !round || v > 0.0);
        let mut seen = vec![false; series];
        let mut parts = |pairs: Vec<(usize, usize)>| -> Vec<String> {
            let mut keys = Vec::new();
            for (s, k) in pairs.into_iter().filter(|&(s, k)| present(s, k)) {
                keys.push(format!("s{s}c{k}"));
                if !std::mem::replace(&mut seen[s], true) {
                    keys.push(format!("s{s}-"));
                }
            }
            keys
        };
        let by_series = |s: usize| (0..sets).map(move |k| (s, k));
        let by_set = |k: usize| (0..series).map(move |s| (s, k));
        let mut steps: Vec<Vec<String>> = vec![vec!["bg".to_string()]];
        match self.delivery {
            BuildDelivery::BackgroundFirst => steps.push(parts((0..series).flat_map(by_series).collect())),
            BuildDelivery::BySeries => steps.extend((0..series).map(|s| parts(by_series(s).collect()))),
            BuildDelivery::ByCategory => steps.extend((0..sets).map(|k| parts(by_set(k).collect()))),
            BuildDelivery::BySeriesElement => steps.extend((0..series).flat_map(by_series).map(|p| parts(vec![p]))),
            BuildDelivery::ByCategoryElement => steps.extend((0..sets).flat_map(by_set).map(|p| parts(vec![p]))),
            // У круговой фон (легенда, название) приходит с первой долей.
            _ => {
                steps.extend((0..sets).map(|k| parts(vec![(0, k)])));
                steps.retain(|s| !s.is_empty());
                if steps.len() > 1 {
                    let bg = steps.remove(0);
                    steps[0].splice(0..0, bg);
                }
            }
        }
        steps.retain(|s| !s.is_empty());
        // «Первый» и «Последний» у Keynote (s58b) — шаги с N по M, как у таблицы.
        if let Some(r) = self.range {
            let first = r.first.max(1) as usize - 1;
            let last = (r.last as usize).min(steps.len());
            steps = if first < last { steps.drain(first..last).collect() } else { Vec::new() };
        }
        steps
    }

    /// Подогнать сборку к изменённой диаграмме: недопустимая для её вида подача — «Все сразу»,
    /// явный диапазон — в пределах нового числа шагов; весь охват — без диапазона (замечание R2).
    pub fn fit_chart(&mut self, chart: &ChartObject) {
        if self.delivery.is_by_chart() && !BuildDelivery::chart_options(chart.kind).contains(&self.delivery) {
            self.delivery = BuildDelivery::AllAtOnce;
        }
        let Some(r) = self.range else { return };
        let count = Self { range: None, ..self.clone() }.chart_steps(chart).len() as u32;
        let last = r.last.min(count);
        let first = r.first.max(1).min(last);
        self.range = if count == 0 || (first <= 1 && last >= count) { None } else { Some(ParagraphRange { first, last }) };
    }

    /// Шаги появления текста по пунктам: номера абзацев каждого шага. Пустые
    /// строки не анимируются; в группе подпункты (уровень глубже) идут с пунктом;
    /// диапазон оставляет шаги с `first` по `last`. Пусто — объект целиком.
    pub fn paragraph_steps(&self, text: &TextContent) -> Vec<Vec<usize>> {
        if self.phase == BuildPhase::Action || !self.delivery.is_by_paragraph() {
            return Vec::new();
        }
        let paragraphs = &text.body.paragraphs;
        let mut steps: Vec<Vec<usize>> = Vec::new();
        let mut head_level = 0u8;
        for (i, p) in paragraphs.iter().enumerate() {
            if p.runs.iter().all(|r| r.text.trim().is_empty()) {
                continue;
            }
            let joins = self.delivery == BuildDelivery::ByParagraphGroup && !steps.is_empty() && p.level > head_level;
            if joins {
                steps.last_mut().unwrap().push(i);
            } else {
                head_level = p.level;
                steps.push(vec![i]);
            }
        }
        if let Some(r) = self.range {
            let first = r.first.max(1) as usize - 1;
            let last = (r.last as usize).min(steps.len());
            steps = if first < last { steps.drain(first..last).collect() } else { Vec::new() };
        }
        steps
    }
}
