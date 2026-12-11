// Emoji for the chat: a picker's worth, and typed emoticons such as :) shown as emoji.

/** The picker's emoji: faces first, then hands and hearts, then a few for the shack. */
export const EMOJI = [
  "🙂", "😀", "😄", "😂", "🤣", "😉", "😊", "😎",
  "🤔", "😮", "😕", "😢", "😴", "🙄", "😬", "🤓",
  "👍", "👎", "👋", "🙏", "👏", "💪", "🤝", "✌️",
  "❤️", "🎉", "🔥", "✅", "❌", "⭐", "💯", "⚡",
  "📻", "📡", "🎙️", "🗺️", "🌍", "☀️", "🌧️", "☕",
];

/** Typed emoticons and what they show as. Longest first, so :-) wins over :). */
const EMOTICONS: [string, string][] = [
  [":-)", "🙂"], [":)", "🙂"],
  [":-D", "😄"], [":D", "😄"],
  [";-)", "😉"], [";)", "😉"],
  [":-(", "🙁"], [":(", "🙁"],
  [":-P", "😛"], [":P", "😛"], [":p", "😛"],
  [":-O", "😮"], [":O", "😮"], [":o", "😮"],
  [":'(", "😢"],
  [":-/", "😕"], [":/", "😕"],
  ["<3", "❤️"],
];

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** An emoticon at the end of a word or on its own ("well:)", "hi :D"), followed by a space, punctuation or the end.
 * One that starts with < or :/ only after a space or the start, so "a<3" and "https://" are left alone. */
const PATTERN = new RegExp(
  `(^|\\s|[^\\s<:/])(${EMOTICONS.map(([t]) => escape(t)).join("|")})(?=$|\\s|[.,!?)])`,
  "g",
);
const SHOWN = new Map(EMOTICONS);

/** The text with its emoticons as emoji. */
export function withEmoji(text: string): string {
  return text.replace(PATTERN, (all, before: string, face: string) => {
    if ((face === "<3" || face.endsWith("/")) && before && !/\s/.test(before)) return all;
    return before + (SHOWN.get(face) ?? face);
  });
}
