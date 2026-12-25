/**
 * One question of each kind in five languages, as a teacher writes it. The
 * scripts are what sets them apart for an editor: Japanese puts no space
 * between words, Korean joins particles to them, and Arabic is read from the
 * right.
 */

/** What the questions of one language say. */
export interface Subject {
  /** The language, a BCP 47 tag. */
  readonly language: string;
  readonly one: {
    readonly text: string;
    /** The options, of which the first is right. */
    readonly options: readonly [string, string, string];
  };
  readonly several: {
    readonly text: string;
    /** The options, of which the first two are right. */
    readonly options: readonly [string, string, string];
  };
  readonly statements: {
    readonly text: string;
    readonly judgements: readonly [string, string];
    /** The statements, of which the first judgement is right, then the second. */
    readonly statements: readonly [string, string];
  };
  readonly typed: { readonly text: string; readonly accepted: string };
  readonly essay: {
    readonly text: string;
    readonly guide: string;
    readonly answer: string;
    /** A word of the text that has help. */
    readonly helped: string;
    /** What the word means. */
    readonly explanation: string;
    /** The word in the language `translatedInto`. */
    readonly translation: string;
    readonly translatedInto: string;
  };
  readonly spoken: { readonly text: string };
  readonly pairs: {
    readonly text: string;
    readonly pairs: readonly [
      readonly [string, string],
      readonly [string, string],
    ];
    /** A match of none. */
    readonly extra: string;
  };
  readonly gaps: {
    readonly text: string;
    /** Words of the text, each with what stands beside it in its list. */
    readonly gaps: readonly [
      readonly [string, string],
      readonly [string, string],
    ];
  };
  readonly words: {
    readonly text: string;
    /** Words of the text to mark, of which the first is right. */
    readonly marked: readonly [string, string];
  };
  readonly places: {
    readonly text: string;
    readonly description: string;
    /** The names of the places, of which the first is right. */
    readonly names: readonly [string, string];
  };
  readonly labels: {
    readonly text: string;
    /** The words, each of the place of the same number. */
    readonly words: readonly [string, string];
  };
  /** The text before two parts, which ask `places` and `labels`. */
  readonly parts: { readonly text: string };
}

export const SUBJECTS: readonly Subject[] = [
  {
    language: "en",
    one: {
      text: "Which planet is known as the red planet?",
      options: ["Mars", "Venus", "Jupiter"],
    },
    several: {
      text: "Which two moons go around Mars?",
      options: ["Phobos", "Deimos", "Titan"],
    },
    statements: {
      text: "What is true of Mars?",
      judgements: ["True", "False"],
      statements: ["It has two moons.", "It is larger than the Earth."],
    },
    typed: {
      text: "What is the highest mountain of Mars called?",
      accepted: "Olympus Mons",
    },
    essay: {
      text: "Why is Mars red?",
      guide: "Names the iron in its dust.",
      answer: "The iron in its dust has rusted.",
      helped: "Mars",
      explanation: "The fourth planet from the Sun.",
      translation: "planet Mars",
      translatedInto: "id",
    },
    spoken: { text: "Say what you would take to Mars." },
    pairs: {
      text: "What is each planet known for?",
      pairs: [
        ["Saturn", "Its rings"],
        ["Mars", "Its red dust"],
      ],
      extra: "Its oceans",
    },
    gaps: {
      text: "Mars is the fourth planet and has two moons.",
      gaps: [
        ["fourth", "third"],
        ["two", "three"],
      ],
    },
    words: {
      text: "Mars go around the Sun in 687 days.",
      marked: ["go", "days"],
    },
    places: {
      text: "Where is the north of the planet?",
      description: "A planet seen from space.",
      names: ["The upper edge", "The lower edge"],
    },
    labels: {
      text: "Label the picture of the planet.",
      words: ["North", "South"],
    },
    parts: { text: "Look at the picture, and do what each part asks." },
  },
  {
    language: "id",
    one: {
      text: "Planet manakah yang dijuluki planet merah?",
      options: ["Mars", "Venus", "Jupiter"],
    },
    several: {
      text: "Manakah dua bulan milik Mars?",
      options: ["Fobos", "Deimos", "Titan"],
    },
    statements: {
      text: "Manakah yang benar tentang Mars?",
      judgements: ["Benar", "Salah"],
      statements: ["Mars punya dua bulan.", "Mars lebih besar dari Bumi."],
    },
    typed: {
      text: "Apa nama gunung tertinggi di Mars?",
      accepted: "Olympus Mons",
    },
    essay: {
      text: "Mengapa Mars berwarna merah?",
      guide: "Menyebut besi dalam debunya.",
      answer: "Besi dalam debunya berkarat.",
      helped: "Mars",
      explanation: "Planet keempat dari Matahari.",
      translation: "the planet Mars",
      translatedInto: "en",
    },
    spoken: { text: "Ceritakan apa yang akan Anda bawa ke Mars." },
    pairs: {
      text: "Apa ciri setiap planet?",
      pairs: [
        ["Saturnus", "Cincinnya"],
        ["Mars", "Debu merahnya"],
      ],
      extra: "Lautannya",
    },
    gaps: {
      text: "Mars adalah planet keempat dan punya dua bulan.",
      gaps: [
        ["keempat", "ketiga"],
        ["dua", "tiga"],
      ],
    },
    words: {
      text: "Mars mengitari Matahari didalam 687 hari.",
      marked: ["didalam", "mengitari"],
    },
    places: {
      text: "Di manakah kutub utara planet ini?",
      description: "Sebuah planet dilihat dari angkasa.",
      names: ["Tepi atas", "Tepi bawah"],
    },
    labels: {
      text: "Beri label pada gambar planet ini.",
      words: ["Utara", "Selatan"],
    },
    parts: { text: "Perhatikan gambar, lalu kerjakan setiap bagian." },
  },
  {
    language: "ja",
    one: {
      text: "「赤い惑星」と呼ばれる惑星はどれですか。",
      options: ["火星", "金星", "木星"],
    },
    several: {
      text: "火星の衛星を二つ選びなさい。",
      options: ["フォボス", "ダイモス", "タイタン"],
    },
    statements: {
      text: "火星について、正しいかどうかを答えなさい。",
      judgements: ["正しい", "正しくない"],
      statements: ["衛星が二つある。", "地球より大きい。"],
    },
    typed: {
      text: "火星で一番高い山の名前を書きなさい。",
      accepted: "オリンポス山",
    },
    essay: {
      text: "火星はなぜ赤いのですか。",
      guide: "砂の中の鉄に触れている。",
      answer: "砂の中の鉄がさびているからです。",
      helped: "火星",
      explanation: "太陽から四番目の惑星。",
      translation: "the planet Mars",
      translatedInto: "en",
    },
    spoken: { text: "火星に何を持って行くか、話してください。" },
    pairs: {
      text: "それぞれの惑星の特徴を選びなさい。",
      pairs: [
        ["土星", "大きな環"],
        ["火星", "赤い砂"],
      ],
      extra: "広い海",
    },
    gaps: {
      text: "火星は太陽から四番目の惑星で、衛星が二つあります。",
      gaps: [
        ["四番目", "三番目"],
        ["二つ", "三つ"],
      ],
    },
    words: {
      text: "火星は太陽の周りを687日で周ります。",
      marked: ["周ります", "太陽"],
    },
    places: {
      text: "この惑星の北はどこですか。",
      description: "宇宙から見た惑星。",
      names: ["上の端", "下の端"],
    },
    labels: { text: "惑星の図に名前を入れなさい。", words: ["北", "南"] },
    parts: { text: "図を見て、それぞれの問いに答えなさい。" },
  },
  {
    language: "ko",
    one: {
      text: "‘붉은 행성’이라고 불리는 행성은 무엇입니까?",
      options: ["화성", "금성", "목성"],
    },
    several: {
      text: "화성의 위성을 두 개 고르십시오.",
      options: ["포보스", "데이모스", "타이탄"],
    },
    statements: {
      text: "화성에 대한 설명이 맞는지 고르십시오.",
      judgements: ["맞다", "틀리다"],
      statements: ["위성이 두 개 있다.", "지구보다 크다."],
    },
    typed: {
      text: "화성에서 가장 높은 산의 이름을 쓰십시오.",
      accepted: "올림푸스 산",
    },
    essay: {
      text: "화성은 왜 붉습니까?",
      guide: "먼지 속의 철을 말한다.",
      answer: "먼지 속의 철이 녹슬었기 때문입니다.",
      helped: "화성",
      explanation: "태양에서 네 번째 행성.",
      translation: "the planet Mars",
      translatedInto: "en",
    },
    spoken: { text: "화성에 무엇을 가져갈지 말하십시오." },
    pairs: {
      text: "각 행성의 특징을 고르십시오.",
      pairs: [
        ["토성", "큰 고리"],
        ["화성", "붉은 먼지"],
      ],
      extra: "넓은 바다",
    },
    gaps: {
      text: "화성은 네 번째 행성이고 위성이 두 개 있습니다.",
      gaps: [
        ["네 번째", "세 번째"],
        ["두 개", "세 개"],
      ],
    },
    words: {
      text: "화성은 687일 동안 태양을 돕니다.",
      marked: ["동안", "태양"],
    },
    places: {
      text: "이 행성의 북쪽은 어디입니까?",
      description: "우주에서 본 행성.",
      names: ["위쪽 끝", "아래쪽 끝"],
    },
    labels: {
      text: "행성 그림에 이름을 붙이십시오.",
      words: ["북쪽", "남쪽"],
    },
    parts: { text: "그림을 보고 각 물음에 답하십시오." },
  },
  {
    language: "ar",
    one: {
      text: "أي كوكب يُعرف بالكوكب الأحمر؟",
      options: ["المريخ", "الزهرة", "المشتري"],
    },
    several: {
      text: "ما قمرا المريخ؟",
      options: ["فوبوس", "ديموس", "تيتان"],
    },
    statements: {
      text: "ما الصحيح عن المريخ؟",
      judgements: ["صحيح", "خطأ"],
      statements: ["له قمران.", "هو أكبر من الأرض."],
    },
    typed: {
      text: "ما اسم أعلى جبل على المريخ؟",
      accepted: "أوليمبوس مونس",
    },
    essay: {
      text: "لماذا لون المريخ أحمر؟",
      guide: "يذكر الحديد في غباره.",
      answer: "لأن الحديد في غباره قد صدئ.",
      helped: "المريخ",
      explanation: "الكوكب الرابع من الشمس.",
      translation: "the planet Mars",
      translatedInto: "en",
    },
    spoken: { text: "قل ماذا ستأخذ معك إلى المريخ." },
    pairs: {
      text: "بماذا يُعرف كل كوكب؟",
      pairs: [
        ["زحل", "حلقاته"],
        ["المريخ", "غباره الأحمر"],
      ],
      extra: "محيطاته",
    },
    gaps: {
      text: "المريخ هو الكوكب الرابع وله قمران اثنان.",
      gaps: [
        ["الرابع", "الثالث"],
        ["اثنان", "ثلاثة"],
      ],
    },
    words: {
      text: "المريخ تدور حول الشمس في 687 يومًا.",
      marked: ["تدور", "الشمس"],
    },
    places: {
      text: "أين شمال هذا الكوكب؟",
      description: "كوكب كما يُرى من الفضاء.",
      names: ["الحافة العليا", "الحافة السفلى"],
    },
    labels: {
      text: "ضع الأسماء على صورة الكوكب.",
      words: ["الشمال", "الجنوب"],
    },
    parts: { text: "انظر إلى الصورة وأجب عن كل جزء." },
  },
];
