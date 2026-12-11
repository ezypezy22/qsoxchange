// Posting a DX cluster spot in the chat, from whichever window it was right-clicked in.
// It goes as an event to every window; the one chat panel that's open (the side panel's, or the
// chat's own window when it's popped out) sends it.
import { emit } from "@tauri-apps/api/event";
import type { Spot } from "$lib/api";

export const CHAT_POST_EVENT = "chat-post";

/** A message for a chat room. */
export interface ChatPost {
  room: string;
  text: string;
}

/** A spot as a chat message: "VK9XX 14025.0 Norfolk Island · CW up 2 (VK2YI 07:12Z)". */
export function spotText(spot: Spot): string {
  const freq = spot.freq_khz.toFixed(1);
  const where = spot.country ? ` ${spot.country}` : "";
  const comment = spot.comment.trim() ? ` · ${spot.comment.trim()}` : "";
  const time = spot.time.length >= 16 ? ` ${spot.time.slice(11, 16)}Z` : "";
  const by = spot.spotter ? ` (${spot.spotter}${time})` : "";
  return `${spot.call} ${freq}${where}${comment}${by}`.slice(0, 500);
}

/** Post a spot in the chat's DX room. */
export function postSpot(spot: Spot): Promise<void> {
  return emit(CHAT_POST_EVENT, { room: "dx", text: spotText(spot) } satisfies ChatPost);
}
