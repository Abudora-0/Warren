// Placeholder matching for the mock screens. Real detection belongs in git/rewrite.rs.
export const isTrailer = (line: string) => /^(co-authored-by:.*\bAI\b|generated with)/i.test(line);

export const stripTrailers = (message: string) =>
  message
    .split("\n")
    .filter((line) => !isTrailer(line))
    .join("\n")
    .trimEnd();
