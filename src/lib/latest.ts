// Something the window keeps as a whole and may change again before it is told what became of the change before (the building's set times): each
// change starts from the one before, not from what LightUsher last said, and is shown at once. No runes here, so that `npm run check` can try it.

/** After it is kept, what LightUsher says should soon be the same. If not, for example changed somewhere else meanwhile, what it says counts. */
const SOON = 3000;

export class Latest<T> {
  #send: (value: T) => Promise<boolean>;
  #show: (value: T | undefined) => void;
  #turn: Promise<void> = Promise.resolve();
  #mine: T | undefined;
  #keptAt: number | undefined;

  /** `send` says whether it was kept. `show` gets what to show in place of what LightUsher says, or undefined when that is right again. */
  constructor(send: (value: T) => Promise<boolean>, show: (value: T | undefined) => void) {
    this.#send = send;
    this.#show = show;
  }

  /** One after another, so that the last one stays. One that is overtaken while it waits is in the later one, and is not sent. */
  set(value: T): Promise<void> {
    this.#mine = value;
    this.#keptAt = undefined;
    this.#show(value);
    this.#turn = this.#turn.then(async () => {
      if (this.#mine !== value) return;
      const kept = await this.#send(value).catch(() => false);
      if (this.#mine !== value) return;
      if (kept) this.#keptAt = Date.now();
      else this.#drop();
    });
    return this.#turn;
  }

  /** What LightUsher says now. */
  heard(value: T) {
    if (this.#keptAt === undefined) return;
    if (JSON.stringify(value) === JSON.stringify(this.#mine) || Date.now() - this.#keptAt > SOON) this.#drop();
  }

  #drop() {
    this.#mine = this.#keptAt = undefined;
    this.#show(undefined);
  }
}
