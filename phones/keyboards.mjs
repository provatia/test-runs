// The keyboards on the glass of either phone: which key gives which letter,
// and what a press does to the face shown.

/** The keyboard of iOS, whose keys the phone tells itself, once for each face. */
export class IPhoneKeyboard {
  /** The face shown: letters, numbers, or symbols. */
  #face = "letters";

  reset() {
    this.#face = "letters";
  }
  /** The place of the key `name`, on the face shown. */
  static #place(keys, ...names) {
    for (const name of names) {
      const place = keys.get(name) ?? keys.get(name.toUpperCase()) ?? keys.get(name.toLowerCase());
      if (place) return place;
    }
    return undefined;
  }
  async #faceKeys(phone, face) {
    return phone.faces.get(face) ?? (await phone.readKeys(face));
  }
  async #turn(phone, face) {
    if (this.#face === face) return;
    const keys = await this.#faceKeys(phone, this.#face);
    const place = IPhoneKeyboard.#place(keys, "more", "numbers", "angka", "letters", "huruf");
    if (!place) throw new Error(`no key to ${face} among ${[...keys.keys()].join(" ")}`);
    await phone.tapGlass(...place);
    this.#face = face;
    await new Promise((resolve) => setTimeout(resolve, 350));
    // On a slow machine the face changes later than the press.
    const sign = face === "letters" ? "q" : "1";
    for (let turn = 0; !phone.faces.has(face); turn += 1) {
      const read = await phone.readKeys(face);
      if (IPhoneKeyboard.#place(read, sign) || turn > 5) break;
      phone.faces.delete(face);
      await new Promise((resolve) => setTimeout(resolve, 700));
    }
  }
  static #faceOf(letter) {
    return /[a-zA-Z ]/.test(letter) ? "letters" : "numbers";
  }
  /** Types `text` as thumbs do, `apart` milliseconds from key to key. */
  async type(phone, text, { apart = 90 } = {}) {
    let run = [];
    const { move, down, up, pause } = phone.constructor;
    const flush = async () => {
      if (run.length > 0) await phone.fingers(run);
      run = [];
    };
    for (const letter of text) {
      const face = letter === " " ? this.#face : IPhoneKeyboard.#faceOf(letter);
      if (face !== this.#face) {
        await flush();
        await this.#turn(phone, face);
      }
      const keys = await this.#faceKeys(phone, this.#face);
      const place = letter === " " ? IPhoneKeyboard.#place(keys, "space", "spasi") : IPhoneKeyboard.#place(keys, letter);
      if (!place) throw new Error(`no key for ${letter} among ${[...keys.keys()].join(" ")}`);
      run.push(move(...place), down, pause(40), up, pause(apart));
      // The numbers give way to the letters after a space or an apostrophe.
      if (this.#face === "numbers" && (letter === " " || letter === "'")) {
        await flush();
        await new Promise((resolve) => setTimeout(resolve, 300));
        this.#face = "letters";
      }
      if (run.length > 200) await flush();
    }
    await flush();
  }
  /** Where the letters of `word` stand. */
  async placesOf(phone, word) {
    const keys = await this.#faceKeys(phone, this.#face);
    return [...word].map((letter) => IPhoneKeyboard.#place(keys, letter));
  }
  async press(phone, name) {
    const names = {
      space: ["space", "spasi"],
      delete: ["delete", "hapus"],
      return: ["Return", "return", "Go", "go", "Buka", "buka", "Enter", "Selesai"],
      shift: ["shift"],
      emoji: ["emoji", "Next keyboard", "Papan Ketik Berikutnya", "Emoji"],
    }[name] ?? [name];
    const keys = await this.#faceKeys(phone, this.#face);
    const place = IPhoneKeyboard.#place(keys, ...names);
    if (!place) throw new Error(`no key ${name} among ${[...keys.keys()].join(" ")}`);
    await phone.tapGlass(...place);
  }
}

/**
 * The keyboard of Android. Its rows are found by touching them on a plain
 * page; in a row the keys of Gboard have a tenth of the width each.
 */
export class AndroidKeyboard {
  #phone;
  #face = "letters";
  /** The middle of each row on the glass, for each width of it. */
  #rows = new Map();
  constructor(phone) {
    this.#phone = phone;
  }
  reset() {
    this.#face = "letters";
  }
  static ROWS = {
    letters: ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
    numbers: ["1234567890", "@#$_&-+()/", "*\"':;!?"],
  };
  /** Touches the plain field's keyboard from its foot up, and notes which key answers where. */
  async learn(field = "#entry") {
    const phone = this.#phone;
    const { width, height } = phone;
    const value = () => phone.js((field) => P.find(field)[0].value, field);
    const x = Math.round(width * 0.46);
    const step = Math.round(height * 0.012);
    const found = {};
    let before = await value();
    for (let y = height - Math.round(height * 0.03); y > height * 0.3; y -= step) {
      phone.shell(`input tap ${x} ${y}`);
      await new Promise((resolve) => setTimeout(resolve, 260));
      const now = await value();
      if (now === before) {
        if (found.t !== undefined) break;
        continue;
      }
      const letter = now.length === before.length + 1 && now.startsWith(before) ? now.at(-1).toLowerCase() : `? ${JSON.stringify(now)}`;
      before = now;
      if (!/^[tgv ]$/.test(letter)) {
        phone.note(`at ${y} the keyboard gave ${letter}`);
        if (found.t !== undefined) break;
        continue;
      }
      // A word the keyboard proposes brings a space as well: it is no row.
      if (found[letter] && found[letter].at(-1) - y > step * 1.5) break;
      (found[letter] ??= []).push(y);
    }
    const middle = (letter) => {
      const each = found[letter];
      if (!each) throw new Error(`no row of ${JSON.stringify(letter)}: ${JSON.stringify(found)}`);
      return (each[0] + each.at(-1)) / 2;
    };
    const rows = [middle("t"), middle("g"), middle("v"), middle(" ")];
    this.#rows.set(width, rows);
    await phone.js((field) => { P.find(field)[0].value = ""; }, field);
    phone.note("the rows of the keyboard", rows, found);
    this.reset();
  }
  get #here() {
    const rows = this.#rows.get(this.#phone.width);
    if (!rows) throw new Error(`the keyboard of a glass ${this.#phone.width} wide is not known`);
    return rows;
  }
  key(name) {
    const { width } = this.#phone;
    const rows = this.#here;
    const at = (part, row) => [width * part, rows[row]];
    switch (name) {
      case "space": return at(0.5, 3);
      case "delete": return at(0.94, 2);
      case "shift": return at(0.06, 2);
      case "face": return at(0.06, 3);
      case "comma": return at(0.2, 3);
      case "emoji": return at(0.3, 3);
      case "period": return at(0.8, 3);
      case "return": return at(0.93, 3);
      default: throw new Error(`no key ${name}`);
    }
  }
  /** The place of a letter on the face shown. */
  #letter(letter) {
    const { width } = this.#phone;
    const rows = this.#here;
    if (letter === " ") return this.key("space");
    if (letter === ".") return this.key("period");
    if (letter === ",") return this.key("comma");
    for (const [row, keys] of AndroidKeyboard.ROWS[this.#face].entries()) {
      const index = keys.indexOf(letter);
      if (index < 0) continue;
      const indent = (1 - keys.length / 10) / 2;
      return [width * (indent + (index + 0.5) / 10), rows[row]];
    }
    return undefined;
  }
  /** The places to touch for `text`, one after another, faces turned between them. */
  placesOf(text) {
    const places = [];
    for (const raw of text) {
      const letter = raw.toLowerCase();
      let place = this.#letter(letter);
      if (!place) {
        this.#face = this.#face === "letters" ? "numbers" : "letters";
        places.push(this.key("face"));
        place = this.#letter(letter);
        if (!place) throw new Error(`no key for ${raw}`);
      }
      places.push(place);
      // The letters come back after a space.
      if (this.#face === "numbers" && letter === " ") this.#face = "letters";
    }
    return places;
  }
}
