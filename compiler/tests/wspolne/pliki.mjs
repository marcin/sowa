// Udawany localStorage, w którym jeden plik może mieć najwyżej 1000 bajtów.
export class Files extends Map {
  get length() { return this.size; }
  key(i) { return [...this.keys()][i]; }
  getItem(k) { return this.get(k) ?? null; }
  setItem(k, v) {
    if (v.length > 1000) throw new Error("brak miejsca");
    this.set(k, v);
  }
  removeItem(k) { this.delete(k); }
}
