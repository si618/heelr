// The part of Prism that logic.js calls. `just typecheck` reads this file in place of
// prism.js, which `just vendor-prism` writes and nobody checks.

/** A piece of text Prism gave a name to. Its content is text, a token, or a list of both. */
export interface Token {
  type: string;
  alias?: string | string[];
  content: string | Token | (string | Token)[];
}

declare const Prism: {
  /** Each grammar by its name, such as `rust`. */
  languages: Record<string, object>;
  /** Cuts `text` into the tokens of `grammar`, and the text between them. */
  tokenize(text: string, grammar: object): (string | Token)[];
};

export default Prism;
