// Адрес файла из медиатеки документа для <img> и CSS: его отдаёт протокол mkmedia ядра.
export function mediaUrl(doc: string, media: string): string {
  return `mkmedia://localhost/${encodeURIComponent(doc)}/${encodeURIComponent(media)}`;
}
