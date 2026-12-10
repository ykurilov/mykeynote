// Действия «Галереи изображений»: листание стрелками, вкладка «Галерея» инспектора,
// вставка и перетаскивание картинок в галерею — как в Keynote 14.5.
import { open } from "@tauri-apps/plugin-dialog";
import type { SlideObject } from "../bindings/SlideObject";
import { core } from "../core/api";
import { useDocument } from "../core/store";
import { execute, seal, updateObjects } from "./actions";
import { notifyConversionNotes } from "./conversionNotice";
import { editorApi } from "./editorApi";
import { addGalleryImages, galleryOf, galleryTransitionOf, syncGalleryBuilds } from "./logic/gallery";
import { fileBaseName, IMAGE_EXTENSIONS } from "./logic/media";

/** Правка одной галереи одним шагом отмены (включая синхронизацию отдельных сборок кадров при изменении их числа). */
export async function editGallery(id: string, f: (o: SlideObject) => SlideObject, label: string): Promise<void> {
  const state = useDocument.getState();
  const slide = state.presentation?.slides.find((s) => s.id === state.currentSlide);
  const current = slide?.objects.find((o) => o.id === id);
  if (slide && current && galleryOf(current)) {
    const nextObj = f(current);
    const nextGallery = galleryOf(nextObj);
    if (nextGallery) {
      const nextBuilds = syncGalleryBuilds(slide.builds, nextObj, galleryTransitionOf(nextGallery));
      if (nextBuilds) {
        await execute({
          type: "batch",
          label,
          commands: [
            { type: "updateObjects", slide: slide.id, objects: [nextObj] },
            { type: "setBuilds", slide: slide.id, builds: nextBuilds },
          ],
        });
        await seal();
        return;
      }
    }
  }
  await updateObjects((o) => (o.id === id && galleryOf(o) ? f(o) : o), { ids: [id], label });
  await seal();
}

/** Добавить файлы картинок в галерею; видимым становится последний. */
export async function addGalleryFiles(id: string, paths: string[]): Promise<void> {
  const d = useDocument.getState().doc;
  const images = paths.filter((p) => IMAGE_EXTENSIONS.includes(p.split(".").pop()?.toLowerCase() ?? ""));
  if (!d || !images.length) return;
  try {
    const added = await Promise.all(images.map((p) => core.addMedia(d, p)));
    await editGallery(id, (o) => addGalleryImages(o, added.map((a, i) => ({ media: a.media.id, fileName: fileBaseName(images[i]) }))), "добавление изображений");
    notifyConversionNotes(added);
  } catch (e) {
    useDocument.setState({ error: `Не удалось добавить изображение: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

/** Картинка из буфера обмена — в галерею. */
export async function addGalleryBytes(id: string, bytes: Uint8Array): Promise<void> {
  const d = useDocument.getState().doc;
  if (!d) return;
  try {
    const added = await editorApi.addMediaBytes(d, bytes);
    await editGallery(id, (o) => addGalleryImages(o, [{ media: added.media.id }]), "добавление изображения");
    notifyConversionNotes([added]);
  } catch (e) {
    useDocument.setState({ error: `Не удалось добавить изображение: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

/** «+» в списке «Изображения»: окно выбора файлов. */
export async function addGalleryImagesFromDialog(id: string): Promise<void> {
  const picked = await open({ multiple: true, directory: false, filters: [{ name: "Картинки", extensions: IMAGE_EXTENSIONS }] });
  const paths = Array.isArray(picked) ? picked : typeof picked === "string" ? [picked] : [];
  await addGalleryFiles(id, paths);
}
