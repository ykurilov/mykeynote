// Браузерные тесты: у каждого файла своё хранилище настроек в памяти.
// Файлы идут параллельно в одном браузере и делят настоящий localStorage: запись в одном (например, сброс
// настроек в тесте окна «Настройки») рассылает событие «storage» остальным, а приложение по нему, как второе окно,
// перечитывает настройки — посреди чужого теста пропадали линейки и менялся цвет направляющих.
class MemoryStorage implements Storage {
  private items = new Map<string, string>();
  get length() {
    return this.items.size;
  }
  clear() {
    this.items.clear();
  }
  getItem(key: string) {
    return this.items.get(key) ?? null;
  }
  key(index: number) {
    return [...this.items.keys()][index] ?? null;
  }
  removeItem(key: string) {
    this.items.delete(key);
  }
  setItem(key: string, value: string) {
    this.items.set(key, String(value));
  }
}

Object.defineProperty(window, "localStorage", { configurable: true, value: new MemoryStorage() });
