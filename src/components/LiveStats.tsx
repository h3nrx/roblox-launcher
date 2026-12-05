import { isLive } from "../lib/format";
import { useStore } from "../lib/store";
import { AnimatedNumber, Sparkline } from "./ui";

const GB = 1024 ** 3;

/** Running / in-game counts plus total CPU and memory, with live sparklines. */
export function LiveStats() {
  const { sessions, history } = useStore();
  const live = sessions.filter((s) => isLive(s.state));
  const running = live.filter((s) => s.pid);
  const inGame = live.filter((s) => s.state === "inGame").length;
  const cpu = history.cpu.at(-1) ?? 0;
  const ram = history.ram.at(-1) ?? 0;
  const big = ram >= GB;

  return (
    <div className="card stat-strip">
      <div className="stat">
        <span className="label">Running</span>
        <span className="value">
          <AnimatedNumber value={running.length} />
        </span>
      </div>
      <div className="stat">
        <span className="label">In game</span>
        <span className="value">
          <AnimatedNumber value={inGame} />
          {running.length > 0 && <small>/ {running.length}</small>}
        </span>
      </div>
      <div className="stat">
        <span className="label">CPU</span>
        <span className="value">
          <AnimatedNumber value={cpu} format={(n) => n.toFixed(1)} />
          <small>%</small>
        </span>
        <Sparkline values={history.cpu} max={Math.max(20, ...history.cpu)} height={44} />
      </div>
      <div className="stat">
        <span className="label">Memory</span>
        <span className="value">
          <AnimatedNumber value={big ? ram / GB : ram / 1024 ** 2} format={(n) => (big ? n.toFixed(1) : String(Math.round(n)))} />
          <small>{big ? "GB" : "MB"}</small>
        </span>
        <Sparkline values={history.ram} max={Math.max(GB, ...history.ram) * 1.15} height={44} />
      </div>
    </div>
  );
}
