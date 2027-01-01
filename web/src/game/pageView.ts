import type { GameView } from "../api/generated/GameView";
import type { QueuedClient } from "../api/generated/QueuedClient";

/** What one client's page is drawn from: everything the server sent about them, and the case. */
export type PageView = QueuedClient & Pick<GameView, "case">;
