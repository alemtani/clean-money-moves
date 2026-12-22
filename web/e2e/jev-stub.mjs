// A stub of OpenRouter's Decisions API (DESIGN.md §6.7) for the E2E run, so grading never
// reaches the real Jev. Each reason is answered by what it carries:
//   "[p=0.45]" a probability of 0.45 (otherwise 1)
//   "[slow]"   the answer comes after 3 s, so the debrief shows grading pending
//   "[fail]"   503, so the round fails
// Every other answer comes after 300 ms.
import { createServer } from "node:http";

const port = Number(process.env.JEV_STUB_PORT ?? 8788);

createServer((req, res) => {
  if (req.method !== "POST") {
    res.writeHead(200).end("jev stub");
    return;
  }
  let body = "";
  req.on("data", (chunk) => (body += chunk));
  req.on("end", () => {
    const request = JSON.parse(body);
    const reason = String(request.state?.player_reason ?? "");
    const credit = Number(/\[p=([0-9.]+)\]/.exec(reason)?.[1] ?? 1);
    const answer = () => {
      if (reason.includes("[fail]")) {
        res.writeHead(503).end("overloaded");
        return;
      }
      res.writeHead(200, { "content-type": "application/json" }).end(
        JSON.stringify({
          model: `${request.model}`,
          answers: { meets_criteria: { type: "noul", noul: credit } },
        }),
      );
    };
    setTimeout(answer, reason.includes("[slow]") ? 3000 : 300);
  });
}).listen(port, "127.0.0.1");
