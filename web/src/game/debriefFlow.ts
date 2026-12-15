import type { AccountId } from "../api/generated/AccountId";
import type { DebriefView } from "../api/generated/DebriefView";
import type { FlowGraph } from "../api/generated/FlowGraph";
import type { GameView } from "../api/generated/GameView";
import type { Detail } from "../graph/GraphCard";
import type { GraphSelection } from "../graph/LayeredGraph";
import type { GraphInput } from "../graph/layout";

export type FlowModel = {
  input: GraphInput;
  details: Map<string, Detail>;
  hops: { id: string; when: string }[];
  span: string;
};

export function hopColumns(_flow: FlowGraph): { columns: AccountId[][]; below: AccountId[] } {
  throw new Error("not yet");
}

export function debriefFlow(_view: GameView, _debrief: DebriefView): FlowModel {
  return { input: { columns: [], edges: [] }, details: new Map(), hops: [], span: "" };
}

export function flowAt(
  _model: FlowModel,
  _at: number,
): { input: GraphInput; selected: GraphSelection; status: string } {
  throw new Error("not yet");
}
