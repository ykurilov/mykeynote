// Комментарии к слайду из окна: добавить, править, удалить, показать и спрятать.
import { invoke } from "@tauri-apps/api/core";

import type { CommentColor } from "../bindings/CommentColor";
import type { SlideComment } from "../bindings/SlideComment";
import { useDocument } from "../core/store";
import { currentSlide, execute, goToSlide, seal, selectedObjects } from "./actions";
import { useEditor } from "./editorState";
import { authorColor, canComment, menuComment, neighbourComment, newComment, withCommentText, withoutComment } from "./logic/comments";

let userName: Promise<string> | null = null;
let userNameNow: string | null = null;

/** Имя автора — полное имя пользователя macOS, как у Keynote. */
const author = () =>
  (userName ??= invoke<string>("editor_user_name")
    .catch(() => "")
    .then((name) => (userNameNow = name)));

/** Имя автора загружено — галочку «Авторский цвет» пора поставить по нему. */
export const authorNameLoaded = (): Promise<string> => author();

/** Свой «Авторский цвет» для галочки в меню: пока имя не известно — жёлтый. */
export function myAuthorColor(): CommentColor {
  return authorColor(useDocument.getState().documentPresentation?.commentColors, userNameNow ?? "");
}

/** «Вид › Комментарии › Авторский цвет»: цвет своих стикеров, шаг отмены «установку авторского цвета». */
export async function setMyAuthorColor(color: CommentColor) {
  const name = await author();
  if (authorColor(useDocument.getState().documentPresentation?.commentColors, name) === color) return;
  await execute({ type: "setAuthorColor", author: name, color });
}

const commentsOf = (slide: string): SlideComment[] => useDocument.getState().presentation?.slides.find((s) => s.id === slide)?.comments ?? [];

/** «Комментарий»: пустой стикер у выбранного объекта (или в центре слайда), сразу открыт для ввода. */
export async function addComment() {
  const slide = currentSlide();
  if (!slide || useDocument.getState().layoutMode) return;
  const picked = selectedObjects();
  if (!canComment(picked)) return;
  const size = useDocument.getState().presentation?.slideSize;
  const at = size ? { x: size.width / 2, y: size.height / 2 } : undefined;
  const c = newComment({ author: await author(), object: picked.length === 1 ? picked[0] : undefined, at, now: new Date() });
  if (commentsHidden()) await setCommentsHidden(false);
  await execute({ type: "setComments", slide: slide.id, comments: [...commentsOf(slide.id), c] });
  useEditor.setState({ openComment: c.id });
}

/** Ввод текста: правки одного комментария склеиваются в шаг отмены до закрытия. */
export function setCommentText(slide: string, id: string, text: string) {
  return execute({ type: "setComments", slide, comments: withCommentText(commentsOf(slide), id, text) }, `comment:${id}`);
}

export async function deleteComment(slide: string, id: string) {
  if (useEditor.getState().openComment === id) useEditor.setState({ openComment: null });
  await execute({ type: "setComments", slide, comments: withoutComment(commentsOf(slide), id) });
}

/** Закрыть стикер; пустой комментарий не остаётся. */
export async function closeComment(slide: string, id: string) {
  useEditor.setState({ openComment: null });
  await seal();
  const c = commentsOf(slide).find((k) => k.id === id);
  if (c && !c.text.trim()) await execute({ type: "setComments", slide, comments: withoutComment(commentsOf(slide), id) });
}

/** Последний комментарий, к которому переходили: Keynote помнит его и после закрытия стикера. */
let visited: string | null = null;

/** Стрелки ‹ › стикера: закрыть текущий и открыть соседний, перейдя на его слайд. */
export async function openNeighbourComment(slide: string, id: string, step: -1 | 1) {
  const next = neighbourComment(useDocument.getState().presentation?.slides ?? [], id, step);
  if (!next) return;
  await closeComment(slide, id);
  if (next.slide !== slide) goToSlide(next.slide);
  visited = next.id;
  useEditor.setState({ openComment: next.id });
}

export const commentsHidden = () => useDocument.getState().documentPresentation?.view.commentsHidden ?? false;

/** «Показать/Скрыть комментарии» — вид окна, в историю отмены не встаёт. */
export function setCommentsHidden(hidden: boolean) {
  const view = useDocument.getState().documentPresentation?.view;
  if (!view || (view.commentsHidden ?? false) === hidden) return Promise.resolve(null);
  const { commentsHidden: _old, ...rest } = view;
  if (hidden) useEditor.setState({ openComment: null });
  return useDocument.getState().execute({ type: "setView", view: hidden ? { ...rest, commentsHidden: true } : rest });
}

/** «Вид › Комментарии › Скрыть/Показать комментарии». */
export const toggleComments = () => setCommentsHidden(!commentsHidden());

/** «Следующий/Предыдущий комментарий»: по кругу от открытого или запомненного, иначе от текущего слайда. */
export async function stepComment(step: -1 | 1) {
  if (commentsHidden()) return;
  const open = useEditor.getState().openComment;
  const next = menuComment(useDocument.getState().presentation?.slides ?? [], currentSlide()?.id, open ?? visited, step);
  if (!next || next.id === open) return;
  const openSlide = open ? useDocument.getState().presentation?.slides.find((s) => s.comments?.some((c) => c.id === open))?.id : undefined;
  if (open && openSlide) await closeComment(openSlide, open);
  if (next.slide !== currentSlide()?.id) goToSlide(next.slide);
  visited = next.id;
  useEditor.setState({ openComment: next.id });
}
