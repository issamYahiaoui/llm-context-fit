// Conventional commit types are enforced; subject case is not, because subjects often start
// with a proper name or acronym (README, VHS, PyO3) that the case rule reads as a sentence.
export default {
  extends: ["@commitlint/config-conventional"],
  rules: { "body-max-line-length": [0], "subject-case": [0] },
};
