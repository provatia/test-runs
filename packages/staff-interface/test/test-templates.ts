/**
 * The test templates that the unit tests and the pictures show. One with the
 * identifier of a template of the release holds what that one holds; a made-up
 * one has a name and an identifier that no template of the release has.
 */
import type {
  TemplateSection,
  TemplateSummary,
  TestTemplate,
  TestTemplates,
} from "@provatia/platform-client";

/**
 * A section of 5 points a question, all of them choices, whose worst answer
 * gives `least`.
 */
const choices = (
  qti_identifier: string,
  title: string,
  question_count: number,
  least = 0,
): TemplateSection => ({
  qti_identifier,
  title,
  question_count,
  question_kinds: ["choice"],
  points: 5 * question_count,
  answer_points: { least, most: 5 },
});

/** The template of the release that has one test part with three sections. */
export const CIVIL_SERVICE: TestTemplate = {
  id: "civil-service-basic-competence",
  group: "civil_service",
  name: {
    en: "Civil servants: basic competence",
    id: "Kompetensi dasar CPNS",
  },
  description: {
    en: "National insight, general intelligence, personal traits",
    id: "Wawasan kebangsaan, intelegensia umum, karakteristik pribadi",
  },
  search_words: ["asn", "pns", "tes", "seleksi"],
  parts: [
    {
      title: "Seleksi Kompetensi Dasar",
      time_limit_seconds: 6000,
      sections: [
        choices("TWK", "Tes Wawasan Kebangsaan", 30),
        choices("TIU", "Tes Intelegensia Umum", 35),
        choices("TKP", "Tes Karakteristik Pribadi", 45, 1),
      ],
    },
  ],
  estimated_scores: [],
  cohort_scores: [],
};

/**
 * A made-up template of several test parts: one with sections, one whose
 * wrong answers cost points, and one with places.
 */
export const ENGLISH_FOR_GUIDES: TestTemplate = {
  id: "english-for-tour-guides",
  group: "english",
  name: {
    en: "English for tour guides: listening, reading, writing",
    id: "Bahasa Inggris untuk pemandu wisata: mendengarkan, membaca, menulis",
  },
  description: {
    en: "Announcements and brochures; writing a reply, then a story",
    id: "Pengumuman dan brosur; menulis balasan, lalu cerita",
  },
  search_words: ["tourism", "pariwisata"],
  parts: [
    {
      title: "Listening",
      time_limit_seconds: 1800,
      sections: [1, 2].map((number) => ({
        qti_identifier: `LISTENING${String(number)}`,
        title: `Listening, Part ${String(number)}`,
        question_count: 10,
        question_kinds: ["typed"],
        points: 10,
        answer_points: { least: 0, most: 1 },
      })),
    },
    {
      title: "Reading",
      time_limit_seconds: 3600,
      sections: [
        {
          qti_identifier: "READING",
          title: "Reading",
          question_count: 40,
          question_kinds: ["choice", "typed"],
          points: 40,
          answer_points: { least: -0.25, most: 1 },
        },
      ],
    },
    {
      title: "Writing",
      time_limit_seconds: 3600,
      sections: [
        {
          qti_identifier: "WRITING",
          title: "Writing",
          question_count: 2,
          question_kinds: ["essay"],
          points: 27,
          answer_points: { least: 0, most: 9 },
          places: [
            { points: 9, weight: 1 },
            { points: 9, weight: 2 },
          ],
        },
      ],
    },
  ],
  estimated_scores: [
    "Overall, perkiraan simulasi (simulation estimate)",
    "Listening, perkiraan simulasi (simulation estimate)",
  ],
  cohort_scores: [],
};

/** The two templates of the release that are of Korean, in two groups. */
const KOREAN: readonly TemplateSummary[] = [
  {
    id: "upper-secondary-korean",
    group: "school_subject",
    name: {
      en: "Upper secondary school: Korean",
      id: "Kemampuan akademik SMA dan SMK: Bahasa Korea",
    },
    description: {
      en: "One subject of choice",
      id: "Satu pelajaran pilihan",
    },
    search_words: ["ma", "mak", "kelas", "12", "tes"],
  },
  {
    id: "korean-for-work",
    group: "japanese_and_korean",
    name: {
      en: "Korean for working in Korea",
      id: "Bahasa Korea untuk bekerja di Korea",
    },
    description: {
      en: "Reading and listening",
      id: "Membaca dan mendengarkan",
    },
    search_words: ["hangul", "tki", "pmi", "tes", "g2g"],
  },
];

/** What the platform answers that lists the templates. */
export const TEST_TEMPLATES: TestTemplates = {
  templates: [CIVIL_SERVICE, KOREAN[0], ENGLISH_FOR_GUIDES, KOREAN[1]]
    .filter((template) => template !== undefined)
    .map(({ id, group, name, description, search_words }) => ({
      id,
      group,
      name,
      description,
      search_words,
    })),
};
