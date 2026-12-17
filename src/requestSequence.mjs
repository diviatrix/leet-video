export class RequestSequence {
  #value = 0;

  begin() {
    this.#value += 1;
    return this.#value;
  }

  current(value) {
    return this.#value === value;
  }

  invalidate() {
    this.#value += 1;
  }
}
