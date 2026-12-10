//! Новая фигура в темах Keynote 14.5: заливка, цвет и шрифт надписи, тень — сняты 05.12 с кадров Keynote
//! («Вставить › Фигура › Закругленный прямоугольник», ввод текста) по каждой теме окна «Выбрать тему».
//! Обводки у новой фигуры нет ни в одной теме. «Мрамора» и «Бетона» в окне Keynote 14.5 нет —
//! у них фигура по-прежнему цвета первого акцента.
use mk_model::{Color, Fill, GradientStop, Shadow};

const fn rgb(v: u32) -> Color {
    Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// (id темы, заливка, надпись).
const SOLID: [(&str, u32, u32); 50] = [
    ("white", 0x000000, 0xffffff),
    ("black", 0xffffff, 0x000000),
    ("classic-white", 0x000000, 0xffffff),
    ("plain-white", 0x479ff8, 0xffffff),
    ("plain-black", 0x489ff8, 0xffffff),
    ("dynamic-color", 0x000000, 0xffffff),
    ("waves-light", 0x54585f, 0xffffff),
    ("waves-dark", 0xffffff, 0x4f6077),
    ("clouds-light", 0x000000, 0xffffff),
    ("clouds-dark", 0xffffff, 0x000000),
    ("dynamic-rainbow", 0x000000, 0xffffff),
    ("minimal-light", 0x54585f, 0xffffff),
    ("graphite", 0xffffff, 0x4f6077),
    ("simple-color", 0x000000, 0xffffff),
    ("color-gradient-light", 0x000000, 0xffffff),
    ("color-gradient", 0xffffff, 0x000000),
    ("salon", 0x818785, 0xffffff),
    ("portfolio", 0x3d5c69, 0xffffff),
    ("silence", 0x4984b8, 0xffffff),
    ("photo-review", 0x253b6a, 0xffffff),
    ("multicolor", 0x000000, 0xffffff),
    ("showcase", 0x000000, 0xffffff),
    ("accent", 0x5e808d, 0x000000),
    ("academic", 0x000031, 0xffffff),
    ("designer", 0x57a3d5, 0xffffff),
    ("exhibition", 0xaababb, 0xffffff),
    ("feature-story", 0x4b4a4b, 0xffffff),
    ("fashion-album", 0x000000, 0xffffff),
    ("classic", 0x80a7c2, 0xffffff),
    ("editorial", 0x6a85a9, 0xffffff),
    ("paper", 0x965850, 0xffffff),
    ("technical", 0x4c92c9, 0xffffff),
    ("project", 0x627797, 0xdedede),
    ("graph-paper", 0x86b9ea, 0xffffff),
    ("chalkboard", 0x97b27c, 0xffffff),
    ("photo-portfolio", 0x6f533d, 0xffffff),
    ("leather", 0x685959, 0xf1ebdd),
    ("handmade", 0x7885a2, 0x3d3c39),
    ("improv", 0x63b0ba, 0xffffff),
    ("sketch", 0x965850, 0xffffff),
    ("kyoto", 0xb49f77, 0xf3f1e1),
    ("felt", 0x8cb5ce, 0xf6f8ec),
    ("craft", 0x65a941, 0xffffff),
    ("parchment", 0x988653, 0xffffff),
    ("renaissance", 0xa6a97c, 0x615c4a),
    ("morocco", 0x77a4bd, 0xf3f1e1),
    ("book-cloth", 0x758481, 0xffffff),
    ("retro", 0x846d56, 0xffffff),
    ("typography", 0x8a7750, 0xffffff),
    ("harmony", 0x5a7a7a, 0xffffff),
];

/// Заливка и цвет надписи новой фигуры темы `id`, как у Keynote; нет замера — `None`.
pub(crate) fn keynote_new_shape(id: &str) -> Option<(Fill, Color)> {
    if id == "ocean" {
        // «Градиент»: сверху вниз от синего к тёмно-синему.
        let stop = |offset, c| GradientStop { offset, color: rgb(c), midpoint: None };
        return Some((Fill::LinearGradient { angle: 90.0, stops: vec![stop(0.0, 0x2a62b7), stop(1.0, 0x1f4591)] }, Color::WHITE));
    }
    SOLID.iter().find(|(t, ..)| *t == id).map(|&(_, fill, label)| (Fill::solid(rgb(fill)), rgb(label)))
}

/// Шрифт стиля «Надпись» (текст фигуры) по кадрам Keynote 14.5 05.12, вкладка «Текст»:
/// (id темы, шрифт, насыщенность, кегль, прописные). Шрифты, которые входят только в приложение
/// Apple, заменены системными, ближайшими по виду (у Keynote — в комментарии). Узких начертаний
/// одного семейства отрисовка не выбирает: «Helvetica Neue Узкий жирный» — просто жирный.
const LABEL: [(&str, &str, u16, f64, bool); 51] = [
    ("white", "Helvetica Neue", 500, 32.0, false),
    ("black", "Helvetica Neue", 500, 32.0, false),
    ("classic-white", "Helvetica Neue", 400, 32.0, false), // Graphik Обычный
    ("plain-white", "Helvetica Neue", 500, 32.0, false),
    ("plain-black", "Helvetica Neue", 500, 32.0, false),
    ("dynamic-color", "Helvetica Neue", 500, 32.0, false),
    ("waves-light", "Helvetica Neue", 300, 32.0, false), // Graphik Легкий
    ("waves-dark", "Helvetica Neue", 300, 32.0, false),  // Graphik Легкий
    ("clouds-light", "Helvetica Neue", 500, 32.0, false),
    ("clouds-dark", "Helvetica Neue", 500, 32.0, false),
    ("dynamic-rainbow", "Helvetica Neue", 600, 22.0, false), // Graphik Полужирный
    ("minimal-light", "Helvetica Neue", 300, 32.0, false),   // Graphik Легкий
    ("graphite", "Helvetica Neue", 300, 32.0, false),        // Graphik Легкий
    ("simple-color", "Helvetica Neue", 500, 32.0, false),
    ("color-gradient-light", "Helvetica Neue", 500, 32.0, false), // Graphik Средний
    ("color-gradient", "Helvetica Neue", 500, 32.0, false),       // Graphik Средний
    ("ocean", "Helvetica", 300, 32.0, false),
    ("salon", "Gill Sans", 300, 50.0, false),
    ("portfolio", "Helvetica Neue", 300, 50.0, false),
    ("silence", "Helvetica Neue", 500, 42.0, false),
    ("photo-review", "Avenir", 500, 32.0, true),
    ("multicolor", "Avenir Next", 800, 30.0, true), // Proxima Nova Сверхжирный
    ("showcase", "Helvetica Neue", 600, 22.0, false), // Graphik Полужирный
    ("accent", "Helvetica Neue", 500, 32.0, false),   // Graphik Средний
    ("academic", "DIN Condensed", 700, 26.0, true),   // Founders Grotesk Condensed Жирный
    ("designer", "DIN Condensed", 700, 40.0, true),
    ("exhibition", "DIN Alternate", 700, 35.0, false),
    ("feature-story", "Baskerville", 400, 30.0, true), // Publico Text
    ("fashion-album", "Didot", 700, 30.0, false),      // Canela Deck Жирный
    ("classic", "Palatino", 400, 44.0, false),
    ("editorial", "Palatino", 400, 42.0, false),
    ("paper", "Gill Sans", 400, 42.0, false),
    ("technical", "Helvetica Neue", 300, 50.0, false),
    ("project", "Helvetica Neue", 400, 42.0, false),
    ("graph-paper", "Marker Felt", 300, 50.0, false),
    ("chalkboard", "Chalkduster", 400, 44.0, false),
    ("photo-portfolio", "Baskerville", 400, 50.0, false),
    ("leather", "Baskerville", 400, 42.0, false),
    ("handmade", "Avenir Next", 500, 42.0, false),
    ("improv", "Helvetica Neue", 700, 42.0, false),
    ("sketch", "Futura", 500, 24.0, true),
    ("kyoto", "Georgia", 400, 44.0, false),
    ("felt", "Palatino", 700, 38.0, false),
    ("craft", "Marker Felt", 300, 50.0, false),
    ("parchment", "Papyrus", 400, 42.0, false),
    ("renaissance", "Didot", 400, 50.0, false),
    ("morocco", "Hoefler Text", 400, 44.0, false),
    ("book-cloth", "Optima", 400, 44.0, false),
    ("retro", "Baskerville", 400, 56.0, false),
    ("typography", "Hoefler Text", 400, 50.0, false),
    ("harmony", "Hoefler Text", 400, 50.0, false),
];

/// Шрифт «Надписи» темы `id`, как у Keynote: (шрифт, насыщенность, кегль, прописные); нет замера — `None`.
pub(crate) fn keynote_label_font(id: &str) -> Option<(&'static str, u16, f64, bool)> {
    LABEL.iter().find(|(t, ..)| *t == id).map(|&(_, family, weight, size, caps)| (family, weight, size, caps))
}

/// Тень новой фигуры по кадрам Keynote 14.5 05.12, вкладка «Стиль», вид «Тень»:
/// (id темы, размывание, сдвиг, непрозрачность %, угол, цвет). У остальных тем — «Нет тени».
const SHADOW: [(&str, f64, f64, u8, f64, u32); 8] = [
    ("ocean", 6.0, 0.0, 80, 45.0, 0x000000),
    ("silence", 4.0, 2.0, 50, 270.0, 0x000000),
    ("chalkboard", 5.0, 0.0, 50, 90.0, 0x000000),
    ("photo-portfolio", 4.0, 3.0, 40, 270.0, 0x000000),
    ("leather", 4.0, 1.0, 60, 0.0, 0x000000),
    ("handmade", 3.0, 2.0, 30, 264.0, 0xffffff),
    ("parchment", 4.0, 2.0, 25, 270.0, 0x000000),
    ("typography", 4.0, 1.0, 50, 0.0, 0x000000),
];

/// Тень новой фигуры темы `id`, как у Keynote; без тени — `None`.
pub(crate) fn keynote_new_shape_shadow(id: &str) -> Option<Shadow> {
    SHADOW.iter().find(|(t, ..)| *t == id).map(|&(_, blur, distance, alpha, angle, color)| {
        let c = rgb(color);
        let mut s = Shadow::drop(Color::rgba(c.r, c.g, c.b, (alpha as f64 * 2.55).round() as u8), 0.0, 0.0, blur);
        s.set_polar(angle, distance);
        s
    })
}
