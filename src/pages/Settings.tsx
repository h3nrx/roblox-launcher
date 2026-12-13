import { useEffect, useRef, useState, type ReactNode } from "react";
import { Cpu, Download, Gauge, Lock, Monitor as MonitorIcon, Palette, Plus, RefreshCw, RotateCw, SlidersHorizontal, Trash2 } from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { useStore } from "../lib/store";
import { applyTheme, loadTheme, THEMES, type ThemeId } from "../lib/theme";
import type { AppSettings, InstallReport, MultiInstanceStatus, PerformanceProfile, Priority, Renderer, RobloxVersion, VaultStatus } from "../lib/types";
import { Button, Field, Modal, NumberInput, PageHead, Segmented, Spinner, Status, Switch } from "../components/ui";

type Setter = <K extends keyof AppSettings>(k: K, v: AppSettings[K]) => void;

const SECTIONS = [
  { id: "client", label: "Roblox client", icon: MonitorIcon },
  { id: "reliability", label: "Reliability", icon: RotateCw },
  { id: "behaviour", label: "Behaviour", icon: SlidersHorizontal },
  { id: "profiles", label: "Profiles", icon: Gauge },
  { id: "security", label: "Security", icon: Lock },
  { id: "appearance", label: "Appearance", icon: Palette },
] as const;

const secs = (ms: number) => ms / 1000;
const ms = (s: number | null) => Math.round((s ?? 0) * 1000);

export function Settings({ vault, onVaultChange }: { vault: VaultStatus; onVaultChange: (s: VaultStatus) => void }) {
  const { settings, setSettings, run, toast } = useStore();
  const [draft, setDraft] = useState<AppSettings | null>(settings);
  const [active, setActive] = useState<string>(SECTIONS[0].id);
  const rootRef = useRef<HTMLDivElement>(null);
  const lockUntil = useRef(0);

  useEffect(() => setDraft(settings), [settings]);

  useEffect(() => {
    const scroller = rootRef.current?.closest(".scroll");
    if (!scroller) return;
    const onScroll = () => {
      if (Date.now() < lockUntil.current) return;
      const top = scroller.getBoundingClientRect().top + 96;
      let current: string = SECTIONS[0].id;
      for (const s of SECTIONS) {
        const el = document.getElementById(`settings-${s.id}`);
        if (el && el.getBoundingClientRect().top <= top) current = s.id;
      }
      if (scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 4) current = SECTIONS[SECTIONS.length - 1].id;
      setActive(current);
    };
    scroller.addEventListener("scroll", onScroll, { passive: true });
    return () => scroller.removeEventListener("scroll", onScroll);
  }, []);

  if (!draft || !settings) return null;

  const set: Setter = (k, v) => setDraft({ ...draft, [k]: v });
  const dirty = JSON.stringify(draft) !== JSON.stringify(settings);
  const save = () =>
    run(async () => {
      setSettings(await api.saveSettings(draft));
      toast("info", "Settings saved");
    });

  const jump = (id: string) => {
    setActive(id);
    lockUntil.current = Date.now() + 900;
    document.getElementById(`settings-${id}`)?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  return (
    <div className="page" ref={rootRef}>
      <PageHead title="Settings" />

      <div className="settings-layout">
        <nav className="settings-nav">
          {SECTIONS.map(({ id, label, icon: Icon }) => (
            <button key={id} className={active === id ? "active" : ""} onClick={() => jump(id)}>
              <Icon size={15} strokeWidth={1.75} />
              {label}
            </button>
          ))}
        </nav>

        <div className="settings-sections">
          <ClientSection draft={draft} set={set} />

          <Section id="reliability" title="Reliability" sub="What happens when a client disconnects or crashes.">
            <Row label="Rejoin delay" desc="Wait this long before rejoining after a disconnect.">
              <Seconds value={draft.rejoinDelayMs} onChange={(v) => set("rejoinDelayMs", v)} />
            </Row>
            <Row label="Teleport grace" desc="Ignore a disconnect if a new join follows within this window.">
              <Seconds value={draft.rejoinGraceMs} onChange={(v) => set("rejoinGraceMs", v)} />
            </Row>
            <Row label="Rejoin limit" desc="Stop rejoining after this many attempts in a window.">
              <NumberInput value={draft.rejoinMaxAttempts} onChange={(v) => set("rejoinMaxAttempts", v ?? 0)} min={0} />
              <span className="t-3 t-sm">in</span>
              <NumberInput value={draft.rejoinWindowSecs / 60} onChange={(v) => set("rejoinWindowSecs", Math.round((v ?? 0) * 60))} min={1} />
              <Unit>min</Unit>
            </Row>
            <Row label="Rejoin the same server" desc="Try the server the client was in before falling back to any server.">
              <Switch checked={draft.rejoinSameServer} onChange={(v) => set("rejoinSameServer", v)} />
            </Row>
            <Row label="Restart delay" desc="Wait this long before restarting a crashed client.">
              <Seconds value={draft.restartDelayMs} onChange={(v) => set("restartDelayMs", v)} />
            </Row>
            <Row label="Restart limit" desc="Maximum restarts for one client.">
              <NumberInput value={draft.restartMax} onChange={(v) => set("restartMax", v ?? 0)} min={0} />
              <Unit />
            </Row>
          </Section>

          <Section id="behaviour" title="Behaviour">
            <Row label="Label windows" desc="Put the account name in each client's window title.">
              <Switch checked={draft.labelWindows} onChange={(v) => set("labelWindows", v)} />
            </Row>
            <Row label="Close clients on exit" desc="Close every client when Roblox Launcher quits.">
              <Switch checked={draft.closeClientsOnExit} onChange={(v) => set("closeClientsOnExit", v)} />
            </Row>
            <Row label="Flag settle time" desc="How long the next launch waits while a client reads its temporary FastFlags.">
              <Seconds value={draft.settleMs} onChange={(v) => set("settleMs", v)} step={0.5} />
            </Row>
            <Row label="Join timeout" desc="Give up on a client that hasn't joined after this long.">
              <Seconds value={draft.joinTimeoutMs} onChange={(v) => set("joinTimeoutMs", v)} min={10} />
            </Row>
          </Section>

          <ProfilesSection draft={draft} set={set} />
          <SecuritySection vault={vault} onVaultChange={onVaultChange} />
          <AppearanceSection />
        </div>
      </div>

      {dirty && (
        <div className="floatbar">
          <span className="label">Unsaved changes</span>
          <Button variant="ghost" size="sm" onClick={() => setDraft(settings)}>
            Discard
          </Button>
          <Button variant="primary" size="sm" onClick={save}>
            Save
          </Button>
        </div>
      )}
    </div>
  );
}

/* ── Layout helpers ──────────────────────────────────────────────────────── */

function Section({ id, title, sub, action, children }: { id: string; title: string; sub?: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section id={`settings-${id}`} className="settings-section">
      <header className="row" style={{ justifyContent: "space-between", alignItems: "flex-end" }}>
        <div>
          <h2 className="t-heading">{title}</h2>
          {sub && <p>{sub}</p>}
        </div>
        {action}
      </header>
      <div className="card">{children}</div>
    </section>
  );
}

function Row({ label, desc, children, stack }: { label: string; desc?: ReactNode; children: ReactNode; stack?: boolean }) {
  return (
    <div className={`setting ${stack ? "stack" : ""}`}>
      <div style={{ minWidth: 0 }}>
        <div className="label">{label}</div>
        {desc && <div className="desc">{desc}</div>}
      </div>
      <div className="control">{children}</div>
    </div>
  );
}

function Unit({ children }: { children?: ReactNode }) {
  return <span className="t-3 t-sm" style={{ width: 24 }}>{children}</span>;
}

function Seconds({ value, onChange, min = 0, step = 1 }: { value: number; onChange: (ms: number) => void; min?: number; step?: number }) {
  return (
    <>
      <NumberInput value={secs(value)} onChange={(v) => onChange(ms(v))} min={min} step={step} />
      <Unit>s</Unit>
    </>
  );
}

/* ── Client ──────────────────────────────────────────────────────────────── */

const KIND: Record<string, string> = {
  official: "Roblox",
  bloxstrap: "Bloxstrap",
  fishstrap: "Fishstrap",
  voidstrap: "Voidstrap",
  custom: "Custom",
  unknown: "Unknown",
};

function ClientSection({ draft, set }: { draft: AppSettings; set: Setter }) {
  const { run, toast } = useStore();
  const [report, setReport] = useState<InstallReport | null>(null);
  const [mi, setMi] = useState<MultiInstanceStatus | null>(null);
  const [checking, setChecking] = useState(false);
  const [latest, setLatest] = useState<RobloxVersion | null>(null);
  const [setupWork, setSetupWork] = useState<"check" | "install" | null>(null);
  const [confirmSetup, setConfirmSetup] = useState(false);

  const refresh = async () => {
    setChecking(true);
    await run(async () => {
      const [r, m] = await Promise.all([api.detectClients(), api.multiInstanceStatus()]);
      setReport(r);
      setMi(m);
    });
    setChecking(false);
  };
  useEffect(() => {
    refresh();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const direct = draft.launchMode === "direct";
  const found = direct ? report?.directChoice : report?.protocolHandler;
  const official = report?.installs.find((client) => client.kind === "official");
  const current = !!latest && official?.version === latest.clientVersionUpload;
  const installLabel = official ? "Update Roblox" : "Install Roblox";
  const bootstrapperRegistered = report?.protocolHandler && report.protocolHandler.kind !== "official";

  async function checkUpdates() {
    setSetupWork("check");
    setLatest(null);
    await run(async () => {
      const [installs, version] = await Promise.all([api.detectClients(), api.latestRobloxVersion()]);
      setReport(installs);
      setLatest(version);
    });
    setSetupWork(null);
  }

  async function runSetup() {
    setConfirmSetup(false);
    setSetupWork("install");
    await run(async () => {
      const updated = await api.installRoblox();
      setReport(updated);
      const installed = updated.installs.find((client) => client.kind === "official");
      if (!installed) {
        toast("warning", "Setup closed, but the official Roblox Player was not detected. Use Detect after setup finishes.");
      } else if (latest && installed.version !== latest.clientVersionUpload) {
        toast("warning", "Setup closed, but the checked version was not detected. Check for updates again.");
      } else {
        toast("info", "Roblox Setup finished. The official Player was detected.");
      }
    });
    setSetupWork(null);
  }

  return (
    <Section
      id="client"
      title="Roblox client"
      sub="Works with the official player and with Bloxstrap or Fishstrap."
      action={
        <Button variant="ghost" size="sm" icon={<RefreshCw size={13} className={checking ? "spin" : ""} />} onClick={refresh} disabled={checking || !!setupWork}>
          Detect
        </Button>
      }
    >
      <Row
        label="Official Roblox Player"
        desc={
          <span aria-live="polite">
            {setupWork === "install"
              ? "Downloading and verifying Roblox Setup. Follow the Roblox installer when it opens."
              : setupWork === "check"
                ? "Checking the latest version with Roblox…"
                : report
                  ? <>{official ? `Installed ${official.version}` : "Not installed"}{latest && ` · Latest ${latest.version}`}</>
                  : "Detecting installations…"}
          </span>
        }
      >
        {current && <Status tone="ok">Up to date</Status>}
        <Button size="sm" variant="ghost" disabled={checking || !!setupWork} onClick={checkUpdates}
          icon={setupWork === "check" ? <Spinner /> : <RefreshCw size={13} />}>
          Check for updates
        </Button>
        {!current && (
          <Button size="sm" variant="primary" disabled={!report || checking || !!setupWork} onClick={() => setConfirmSetup(true)}
            icon={setupWork === "install" ? <Spinner /> : <Download size={14} />}>
            {installLabel}
          </Button>
        )}
      </Row>
      {confirmSetup && (
        <Modal title={installLabel} onClose={() => setConfirmSetup(false)}
          footer={
            <>
              <Button variant="ghost" onClick={() => setConfirmSetup(false)}>Cancel</Button>
              <Button variant="primary" icon={<Download size={14} />} onClick={runSetup}>Download and open Setup</Button>
            </>
          }>
          <p>Downloads the official Windows installer from Roblox. Close any running Roblox clients before continuing.</p>
          {bootstrapperRegistered && <p>Roblox Setup may change the Windows handler currently registered by your bootstrapper.</p>}
        </Modal>
      )}
      <Row
        label="Launch method"
        desc={
          direct
            ? "Starts RobloxPlayerBeta.exe directly. Best process tracking; per-client profiles apply."
            : "Hands each launch to your bootstrapper, which applies its own mods and flags."
        }
      >
        <Segmented
          value={draft.launchMode}
          onChange={(v) => set("launchMode", v)}
          options={[
            { value: "direct", label: "Direct" },
            { value: "protocol", label: "Bootstrapper" },
          ]}
        />
      </Row>
      <Row label={direct ? "Detected client" : "Registered handler"} desc={report ? (direct ? report.directChoice?.exe : report.protocolHandler?.exe) ?? "Nothing found" : "Checking…"}>
        {report && (found ? <Status tone="ok">{direct ? `${KIND[report.directChoice!.kind]} · ${report.directChoice!.version}` : KIND[report.protocolHandler!.kind]}</Status> : <Status tone="warn">Not found</Status>)}
      </Row>
      {direct && (
        <Row label="Client path" desc="Override the detected install. Leave empty to detect automatically." stack>
          <input
            className="input input-mono"
            style={{ width: "100%", textAlign: "left" }}
            placeholder="C:\…\RobloxPlayerBeta.exe"
            value={draft.clientPath ?? ""}
            onChange={(e) => set("clientPath", e.target.value || null)}
            spellCheck={false}
          />
        </Row>
      )}
      <Row
        label="Multiple clients"
        desc={
          !draft.multiInstance
            ? "Only one Roblox client can run at a time."
            : !mi
              ? "Checking…"
              : mi.active
                ? "Ready. Any number of clients can run side by side."
                : "A Roblox window was already open. Close it, then press Detect."
        }
      >
        {draft.multiInstance && mi && !mi.active && <Status tone="warn">Blocked</Status>}
        <Switch checked={draft.multiInstance} onChange={(v) => set("multiInstance", v)} />
      </Row>
    </Section>
  );
}

/* ── Profiles ────────────────────────────────────────────────────────────── */

const EMPTY_PROFILE: PerformanceProfile = {
  id: "",
  name: "",
  fpsCap: null,
  graphicsQuality: null,
  renderer: null,
  fflags: {},
  limits: { cpuRatePercent: null, workingSetMb: null, priority: null, affinityMask: null },
};

function summarize(p: PerformanceProfile) {
  const parts = [
    p.fpsCap && `${p.fpsCap} FPS`,
    p.graphicsQuality && `Graphics ${p.graphicsQuality}`,
    p.limits.cpuRatePercent && `CPU ${p.limits.cpuRatePercent}%`,
    p.limits.workingSetMb && `${p.limits.workingSetMb} MB`,
    Object.keys(p.fflags).length && `${Object.keys(p.fflags).length} flags`,
  ].filter(Boolean);
  return parts.length ? parts.join(" · ") : "Roblox defaults";
}

function ProfilesSection({ draft, set }: { draft: AppSettings; set: Setter }) {
  const { profiles } = useStore();
  const [edit, setEdit] = useState<PerformanceProfile | null>(null);

  return (
    <Section
      id="profiles"
      title="Performance profiles"
      sub="FPS, graphics and resource limits. Applied only while a client runs."
      action={
        <Button size="sm" icon={<Plus size={13} />} onClick={() => setEdit(EMPTY_PROFILE)}>
          New profile
        </Button>
      }
    >
      {profiles.length === 0 ? (
        <div className="empty" style={{ padding: "28px 20px" }}>
          <p>No profiles yet. Clients launch with Roblox's own settings.</p>
        </div>
      ) : (
        <div className="profile-list">
          {profiles.map((p) => (
            <button key={p.id} className="profile-item" onClick={() => setEdit(p)}>
              <span className="avatar avatar-fallback" style={{ width: 32, height: 32, borderRadius: 9 }}>
                <Cpu size={15} />
              </span>
              <span className="col grow" style={{ minWidth: 0 }}>
                <span className="t-strong">{p.name}</span>
                <span className="t-3 t-sm truncate">{summarize(p)}</span>
              </span>
              {draft.defaultProfileId === p.id && <span className="tag">Default</span>}
            </button>
          ))}
        </div>
      )}
      {edit && (
        <ProfileEditor
          initial={edit}
          isDefault={!!edit.id && draft.defaultProfileId === edit.id}
          onDefault={(id) => set("defaultProfileId", id)}
          onClose={() => setEdit(null)}
        />
      )}
    </Section>
  );
}

function ProfileEditor({
  initial,
  isDefault,
  onDefault,
  onClose,
}: {
  initial: PerformanceProfile;
  isDefault: boolean;
  onDefault: (id: string | null) => void;
  onClose: () => void;
}) {
  const { reloadProfiles, run } = useStore();
  const [p, setP] = useState<PerformanceProfile>(() => structuredClone(initial));
  const [flags, setFlags] = useState(() => (Object.keys(initial.fflags).length ? JSON.stringify(initial.fflags, null, 2) : ""));
  const [error, setError] = useState<string | null>(null);
  const setLim = (patch: Partial<PerformanceProfile["limits"]>) => setP({ ...p, limits: { ...p.limits, ...patch } });

  async function save() {
    let fflags: PerformanceProfile["fflags"];
    try {
      fflags = flags.trim() ? JSON.parse(flags) : {};
      if (typeof fflags !== "object" || fflags === null || Array.isArray(fflags)) throw new Error("FastFlags must be a JSON object.");
    } catch (e) {
      setError(errorMessage(e));
      return;
    }
    const ok = await run(async () => {
      await api.saveProfile({ ...p, name: p.name.trim() || "Untitled", fflags });
      await reloadProfiles();
      return true;
    });
    if (ok) onClose();
  }

  async function remove() {
    const ok = await run(async () => {
      await api.deleteProfile(p.id);
      if (isDefault) onDefault(null);
      await reloadProfiles();
      return true;
    });
    if (ok) onClose();
  }

  return (
    <Modal
      wide
      title={initial.id ? "Edit profile" : "New profile"}
      description="Written to a temporary overlay at launch and removed when the client closes."
      onClose={onClose}
      footer={
        <>
          {p.id && (
            <Button variant="ghost" icon={<Trash2 size={14} />} onClick={remove} style={{ marginRight: "auto" }}>
              Delete
            </Button>
          )}
          {p.id && (
            <Button variant="ghost" onClick={() => onDefault(isDefault ? null : p.id)}>
              {isDefault ? "Unset default" : "Make default"}
            </Button>
          )}
          <Button variant="primary" onClick={save}>
            Save profile
          </Button>
        </>
      }
    >
      <Field label="Name">
        <input className="input" autoFocus placeholder="e.g. Low-end AFK" value={p.name} onChange={(e) => setP({ ...p, name: e.target.value })} />
      </Field>
      <div className="grid-3">
        <Field label="FPS cap">
          <NumberInput value={p.fpsCap} onChange={(v) => setP({ ...p, fpsCap: v })} min={1} max={1000} placeholder="Default" />
        </Field>
        <Field label="Graphics (1–21)">
          <NumberInput value={p.graphicsQuality} onChange={(v) => setP({ ...p, graphicsQuality: v })} min={1} max={21} placeholder="Default" />
        </Field>
        <Field label="Renderer">
          <select className="input" value={p.renderer ?? ""} onChange={(e) => setP({ ...p, renderer: (e.target.value || null) as Renderer | null })}>
            <option value="">Automatic</option>
            <option value="d3d11">Direct3D 11</option>
            <option value="vulkan">Vulkan</option>
            <option value="openGl">OpenGL</option>
          </select>
        </Field>
        <Field label="CPU cap (%)">
          <NumberInput value={p.limits.cpuRatePercent} onChange={(v) => setLim({ cpuRatePercent: v })} min={1} max={100} placeholder="None" />
        </Field>
        <Field label="Memory cap (MB)">
          <NumberInput value={p.limits.workingSetMb} onChange={(v) => setLim({ workingSetMb: v })} min={256} step={128} placeholder="None" />
        </Field>
        <Field label="Priority">
          <select className="input" value={p.limits.priority ?? ""} onChange={(e) => setLim({ priority: (e.target.value || null) as Priority | null })}>
            <option value="">Unchanged</option>
            <option value="idle">Idle</option>
            <option value="belowNormal">Below normal</option>
            <option value="normal">Normal</option>
            <option value="aboveNormal">Above normal</option>
            <option value="high">High</option>
          </select>
        </Field>
      </div>
      <Field label="Extra FastFlags" hint="JSON object. Only flags on Roblox's allow-list take effect.">
        <textarea
          className="input input-mono"
          rows={5}
          placeholder={'{\n  "FFlagDebugGraphicsPreferVulkan": true\n}'}
          value={flags}
          onChange={(e) => {
            setFlags(e.target.value);
            setError(null);
          }}
          spellCheck={false}
        />
      </Field>
      {error && <div className="form-error">{error}</div>}
    </Modal>
  );
}

/* ── Security ────────────────────────────────────────────────────────────── */

function SecuritySection({ vault, onVaultChange }: { vault: VaultStatus; onVaultChange: (s: VaultStatus) => void }) {
  const { run, toast } = useStore();
  const [editing, setEditing] = useState(false);
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");

  const close = () => {
    setEditing(false);
    setCurrent("");
    setNext("");
  };
  const change = async (remove: boolean) => {
    const ok = await run(async () => {
      onVaultChange(await api.vaultChangePassword(current || null, remove ? null : next));
      return true;
    });
    if (ok) {
      toast("info", remove ? "Master password removed" : "Master password saved");
      close();
    }
  };

  return (
    <Section id="security" title="Security" sub="Accounts are encrypted on this PC and never leave it except to sign in to Roblox.">
      <Row label="Windows protection" desc="The vault key is bound to your Windows user account.">
        <Status tone="ok">On</Status>
      </Row>
      <Row label="Master password" desc={vault.passwordProtected ? "Required every time you open Roblox Launcher." : "Add a second lock on top of Windows."}>
        <Button size="sm" onClick={() => setEditing(true)}>
          {vault.passwordProtected ? "Change" : "Set password"}
        </Button>
      </Row>
      {editing && (
        <Modal
          title={vault.passwordProtected ? "Change master password" : "Set a master password"}
          description="There's no recovery. If you forget it, you'll need to sign in to each account again."
          onClose={close}
          footer={
            <>
              {vault.passwordProtected && (
                <Button variant="ghost" onClick={() => change(true)} disabled={!current} style={{ marginRight: "auto" }}>
                  Remove password
                </Button>
              )}
              <Button variant="primary" onClick={() => change(false)} disabled={next.length < 8 || (vault.passwordProtected && !current)}>
                Save
              </Button>
            </>
          }
        >
          {vault.passwordProtected && (
            <Field label="Current password">
              <input className="input" type="password" autoFocus value={current} onChange={(e) => setCurrent(e.target.value)} autoComplete="current-password" />
            </Field>
          )}
          <Field label="New password" hint="At least 8 characters.">
            <input
              className="input"
              type="password"
              autoFocus={!vault.passwordProtected}
              value={next}
              onChange={(e) => setNext(e.target.value)}
              autoComplete="new-password"
            />
          </Field>
        </Modal>
      )}
    </Section>
  );
}

/* ── Appearance ──────────────────────────────────────────────────────────── */

function AppearanceSection() {
  const [theme, setTheme] = useState<ThemeId>(loadTheme());
  return (
    <Section id="appearance" title="Appearance">
      <Row label="Theme" desc="Applies instantly.">
        <div className="theme-swatches">
          {THEMES.map((t) => (
            <button
              key={t.id}
              className={`swatch ${theme === t.id ? "active" : ""}`}
              onClick={() => {
                setTheme(t.id);
                applyTheme(t.id);
              }}
            >
              <span style={{ background: t.swatch }} />
              <span>{t.label}</span>
            </button>
          ))}
        </div>
      </Row>
    </Section>
  );
}
