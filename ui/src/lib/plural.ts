/** "1 issue", "2 issues": the count with its noun in the right number. */
export const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`;
