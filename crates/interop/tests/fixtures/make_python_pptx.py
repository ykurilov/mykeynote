import io, struct, zlib
from pptx import Presentation
from pptx.util import Emu, Pt, Inches
from pptx.dml.color import RGBColor
from pptx.enum.shapes import MSO_SHAPE
from pptx.chart.data import CategoryChartData
from pptx.enum.chart import XL_CHART_TYPE

def png(w, h, rgb):
    raw = b''.join(b'\x00' + bytes(rgb) * w for _ in range(h))
    def chunk(t, d):
        c = struct.pack('>I', len(d)) + t + d
        return c + struct.pack('>I', zlib.crc32(t + d) & 0xffffffff)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')

prs = Presentation()
prs.slide_width, prs.slide_height = Inches(13.333), Inches(7.5)
# 1: титул из макета (наследование стилей заполнителей)
s = prs.slides.add_slide(prs.slide_layouts[0])
s.shapes.title.text = "Привет из python-pptx"
s.placeholders[1].text = "Подзаголовок"
s.notes_slide.notes_text_frame.text = "Заметка 1\nВторая строка"
# 2: заголовок и список с уровнями
s = prs.slides.add_slide(prs.slide_layouts[1])
s.shapes.title.text = "Список"
tf = s.placeholders[1].text_frame
tf.text = "Первый"
for lvl, t in [(1, "Вложенный"), (2, "Глубже"), (0, "Снова первый")]:
    p = tf.add_paragraph(); p.text = t; p.level = lvl
# 3: фигуры со стилем темы, картинка с обрезкой, группа, таблица
s = prs.slides.add_slide(prs.slide_layouts[6])
r = s.shapes.add_shape(MSO_SHAPE.ROUNDED_RECTANGLE, Inches(0.5), Inches(0.5), Inches(3), Inches(1.5)); r.text = "Скруглённый"
o = s.shapes.add_shape(MSO_SHAPE.OVAL, Inches(4), Inches(0.5), Inches(2), Inches(2)); o.fill.solid(); o.fill.fore_color.rgb = RGBColor(0x33, 0x99, 0x66); o.rotation = 15
st = s.shapes.add_shape(MSO_SHAPE.STAR_5_POINT, Inches(6.5), Inches(0.5), Inches(2), Inches(2))
ar = s.shapes.add_shape(MSO_SHAPE.RIGHT_ARROW, Inches(9), Inches(0.5), Inches(3), Inches(1)); ar.line.color.rgb = RGBColor(0, 0, 0); ar.line.width = Pt(3)
pic = s.shapes.add_picture(io.BytesIO(png(40, 20, (200, 50, 50))), Inches(0.5), Inches(3), Inches(3), Inches(1.5)); pic.crop_left = 0.1; pic.crop_right = 0.2
g = s.shapes.add_group_shape()
g.shapes.add_shape(MSO_SHAPE.RECTANGLE, Inches(4), Inches(3), Inches(1), Inches(1))
g.shapes.add_shape(MSO_SHAPE.ISOSCELES_TRIANGLE, Inches(5.5), Inches(3), Inches(1), Inches(1))
tb = s.shapes.add_textbox(Inches(7), Inches(3), Inches(4), Inches(1)); tb.text_frame.text = "Надпись"; tb.text_frame.paragraphs[0].runs[0].font.bold = True; tb.text_frame.paragraphs[0].runs[0].font.size = Pt(28)
c = s.shapes.add_connector(1, Inches(1), Inches(6), Inches(4), Inches(7))
tbl = s.shapes.add_table(3, 3, Inches(5), Inches(5), Inches(6), Inches(1.8)).table
for i in range(3):
    for j in range(3):
        tbl.cell(i, j).text = f"{i}:{j}"
tbl.cell(0, 0).merge(tbl.cell(0, 1))
# 4: диаграмма (не переносится → отчёт), скрытый слайд
s = prs.slides.add_slide(prs.slide_layouts[5])
s.shapes.title.text = "Диаграмма"
cd = CategoryChartData(); cd.categories = ["A", "B"]; cd.add_series("Ряд", (1, 2))
s.shapes.add_chart(XL_CHART_TYPE.COLUMN_CLUSTERED, Inches(1), Inches(2), Inches(6), Inches(4), cd)
s._element.set("show", "0")
prs.save("/w/python-pptx.pptx")
