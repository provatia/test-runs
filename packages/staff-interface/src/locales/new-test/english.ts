/**
 * The strings in English that only the ways to a new test and its templates
 * show, which load with them.
 */
import { counted, shown } from "../english.ts";

export const ENGLISH = {
  ways: {
    fromTemplate: "From a template",
    fromScratch: "From scratch",
    fromScratchPurpose: "You decide its parts, times, and questions.",
  },
  templates: {
    title: "Choose a template",
    independence:
      "Provatia is not connected with the organisers of the original tests.",
    find: "Find a template",
    groups: {
      civil_service: "Civil service and its colleges",
      higher_education: "Entry to university",
      school: "School",
      school_subject: "School: one subject of choice",
      english: "English",
      japanese_and_korean: "Japanese and Korean",
      indonesian: "Indonesian",
    },
    subjects: (count: number) => `Show ${counted(count, "subject")}`,
    found: (count: number) => `${counted(count, "template")} found`,
    noneFound:
      "No template has these words. Templates are named by what a test is for, not by the name of a test. They are all listed here, or make the test from scratch.",
  },
  template: {
    time: "Time",
    timeForAll: (time: string) =>
      `${time} for all parts, which candidates divide themselves`,
    timeInParts: (parts: number) =>
      `Each of the ${shown(parts)} parts has its own`,
    timeOfEach: (time: string) => `${time} for each question`,
    count: (count: number) => counted(count, "question"),
    estimatedScores: "Estimated scores",
    whyEstimated:
      "The organiser of the original test does not publish all that these are computed from. Candidates also read that they are estimates.",
    contents: "Questions of the test",
    instructions: "Page of instructions, already in place",
    partsHeading: (first: number, last: number) =>
      `Parts ${shown(first)} ${last === first + 1 ? "and" : "to"} ${shown(last)}`,
    costs: (points: number) =>
      `a wrong answer costs ${counted(points, "point")}`,
    eachGives: (least: number, most: number) =>
      `each option gives ${shown(least)} to ${counted(most, "point")}`,
    points: (given: number, asked: number) =>
      `${shown(given)} of ${counted(asked, "point")}`,
    choose: "Choose",
    chooseFor: (section: string) => `Choose questions for ${section}`,
    change: "Change",
    changeFor: (section: string) => `Change the questions of ${section}`,
    title: "Title of the test",
    titleDescription:
      "Candidates see it. Such as: April practice, evening class.",
    titleRule: "Enter a title of 1 to 200 characters.",
    theTitle: "the title of the test",
    missing: "Still missing",
    tooMany: "Too many",
    otherScoring: "With questions that score another way",
    unknownScoring:
      "With questions of which it is not known what a wrong answer gives",
    more: (count: number) => `${shown(count)} more`,
    whole: "Everything is there.",
    create: "Create the test",
    created: "The test is created.",
    createdBefore:
      "This test was created before your last changes, which are kept in the template. Exchange its questions here, or delete it and create it again.",
    asks: (points: number) => `It takes exactly ${counted(points, "point")}.`,
    refused: (question: string) =>
      `“${question}” cannot stand here any more: it was changed or deleted. Choose another.`,
    kept: "Your choices are kept in this browser. For several days, or with a colleague, use a question set.",
    startOver: "Discard and start over",
    discarded: "Your choices are discarded.",
    isGone: "deleted since you chose it",
    lacks: {
      everything: () => "No question yet.",
      points: (count: number) => `${counted(count, "point")} missing`,
      tooManyPoints: (count: number) => `${counted(count, "point")} too many`,
      questions: (count: number) => `${counted(count, "question")} missing`,
      otherScoring: (count: number) =>
        `${counted(count, "question")} ${count === 1 ? "scores" : "score"} another way`,
    },
  },
  section: {
    title: (section: string) => `Questions for ${section}`,
    whole: "Complete",
    done: "Done",
    none: "No question is chosen yet.",
    chosen: (count: number, last: string) =>
      `${shown(count)} chosen, last ${last}`,
    add: "Add questions",
    paste: "Paste questions",
    from: "Where the questions come from",
    questions: "Questions",
    sets: "Question sets",
    pasted: (count: number, section: string) =>
      `${count === 1 ? "It is" : "They are"} chosen for ${section}.`,
    isChosen: "chosen",
    points: (points: number) => counted(points, "point"),
    usedIn: (section: string) => `used in ${section}`,
    noPoints: "it states no points, so it cannot be counted here",
    otherPoints: (points: number) =>
      `each must give ${counted(points, "point")} here`,
    scoresOtherwise: (must: string) =>
      `It scores another way: ${must}. Open it in Questions and change its points, or remove it here.`,
    otherKind: (kinds: string) => `of another kind than the original: ${kinds}`,
    allTaken: (places: number) =>
      places === 1
        ? "The one place is taken. Remove its question to choose another."
        : `All ${shown(places)} places are taken. Remove a question to choose another.`,
    freePlaces: "Free places",
    place: (number: number, weight: number) =>
      weight === 1
        ? `Task ${shown(number)}`
        : `Task ${shown(number)}, counts ${weight === 2 ? "twice" : `${shown(weight)} times`}`,
    asksFor: (points: number) =>
      `free, for a question of ${counted(points, "point")}`,
    free: (places: number, points: number) =>
      `${places === 1 ? "One place is" : `${shown(places)} places are`} free, each for a question of ${counted(points, "point")}.`,
    someOfSet: (set: string, given: number, held: number) =>
      `${set} gives ${shown(given)} of its ${shown(held)} questions at random, so its points are not certain. Change the set to give them all.`,
    setWithoutPoints: (set: string) =>
      `${set} has a question that states no points, so it cannot be counted here.`,
    setOfOtherPoints: (set: string, points: number) =>
      `The questions of ${set} give other points. Here each must give ${counted(points, "point")}.`,
    setScoredOtherwise: (set: string, must: string) =>
      `${set} has questions that score another way: ${must}. Open them in Questions and change their points, or choose others.`,
    tooLongSet: (set: string, held: number, free: number) =>
      `${set} holds ${counted(held, "question")}, and ${counted(free, "place")} ${free === 1 ? "is" : "are"} left.`,
  },
};
