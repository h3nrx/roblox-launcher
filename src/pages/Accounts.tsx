import { useEffect, useMemo, useState } from "react";
import { Cookie, Copy, FolderInput, LogIn, MoreHorizontal, Play, Plus, RefreshCw, Star, Trash2, Users, X } from "lucide-react";
import { api } from "../lib/api";
import { isLive, relative, STATE_LABEL, STATE_TONE } from "../lib/format";
import { useNav } from "../lib/nav";
import { useStore } from "../lib/store";
import { groupColor } from "../lib/theme";
import type { Account, AccountUpdate } from "../lib/types";
import { Avatar, Button, Check, Empty, Field, IconButton, Menu, Modal, PageHead, Search, Spinner, Status } from "../components/ui";

type Filter = "all" | "favourites" | string;

export function Accounts() {
  const { accounts, groups, sessions, reloadAccounts, reloadGroups, run, toast } = useStore();
  const { go } = useNav();
  const [filter, setFilter] = useState<Filter>("all");
  const [query, setQuery] = useState("");
  const [activeId, setActiveId] = useState<string | null>(null);
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const [importing, setImporting] = useState(false);
  const [addingGroup, setAddingGroup] = useState(false);
  const [groupName, setGroupName] = useState("");
  const [checking, setChecking] = useState(false);

  const liveByAccount = useMemo(() => {
    const m = new Map<string, (typeof sessions)[number]>();
    sessions.filter((s) => isLive(s.state)).forEach((s) => m.set(s.accountId, s));
    return m;
  }, [sessions]);

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    return accounts.filter((a) => {
      if (filter === "favourites" && !a.favourite) return false;
      if (filter !== "all" && filter !== "favourites" && a.groupId !== filter) return false;
      if (!q) return true;
      return [a.username, a.displayName, a.alias ?? "", a.notes, String(a.userId)].some((f) => f.toLowerCase().includes(q));
    });
  }, [accounts, filter, query]);

  const active = accounts.find((a) => a.id === activeId) ?? null;
  const needSignIn = accounts.filter((a) => !a.cookieValid).length;
  const allChecked = visible.length > 0 && visible.every((a) => checked.has(a.id));
  const groupIndex = (id: string | null) => groups.findIndex((g) => g.id === id);

  const toggle = (id: string) =>
    setChecked((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  async function checkSessions(ids: string[]) {
    setChecking(true);
    await run(async () => {
      const list = await api.validateAccounts(ids);
      await reloadAccounts();
      const expired = list.filter((a) => ids.includes(a.id) && !a.cookieValid).length;
      toast(expired ? "warning" : "info", expired ? `${expired} need to sign in again` : "All sessions are valid");
    });
    setChecking(false);
  }

  async function addGroup() {
    const name = groupName.trim();
    setAddingGroup(false);
    setGroupName("");
    if (!name) return;
    const g = await run(() => api.createGroup(name));
    if (g) {
      await reloadGroups();
      setFilter(g.id);
    }
  }

  async function moveTo(groupId: string | null) {
    await run(async () => {
      for (const a of accounts.filter((x) => checked.has(x.id))) {
        await api.updateAccount(a.id, { alias: a.alias, notes: a.notes, favourite: a.favourite, groupId, profileId: a.profileId });
      }
      await reloadAccounts();
    });
  }

  return (
    <div className="page" style={{ paddingBottom: checked.size ? 96 : undefined }}>
      <PageHead
        title="Accounts"
        sub={
          <>
            <span>
              {accounts.length} {accounts.length === 1 ? "account" : "accounts"}
            </span>
            {needSignIn > 0 && <span className="tag tag-warn">{needSignIn} need sign-in</span>}
          </>
        }
        actions={
          <>
            <Button
              icon={checking ? <Spinner /> : <RefreshCw size={14} />}
              disabled={checking || !accounts.length}
              onClick={() => checkSessions(visible.map((a) => a.id))}
            >
              Check sessions
            </Button>
            <Menu
              trigger={(open) => (
                <Button variant="primary" icon={<Plus size={15} />} onClick={open}>
                  Add account
                </Button>
              )}
              items={[
                { label: "Sign in with Roblox", icon: <LogIn size={14} />, hint: "Recommended", onSelect: () => run(api.beginLogin) },
                { label: "Paste a cookie", icon: <Cookie size={14} />, onSelect: () => setImporting(true) },
              ]}
            />
          </>
        }
      />

      <div className="toolbar">
        <Search value={query} onChange={setQuery} placeholder="Search name, @user or ID" />
        <div className="chips">
          <button className={`chip ${filter === "all" ? "active" : ""}`} onClick={() => setFilter("all")}>
            All <span className="count">{accounts.length}</span>
          </button>
          <button className={`chip ${filter === "favourites" ? "active" : ""}`} onClick={() => setFilter("favourites")}>
            <Star size={12} /> Favourites
          </button>
          {groups.map((g, i) => (
            <button key={g.id} className={`chip ${filter === g.id ? "active" : ""}`} onClick={() => setFilter(g.id)}>
              <span className="dot" style={{ background: groupColor(g.color, i) }} />
              {g.name}
              <span className="count">{accounts.filter((a) => a.groupId === g.id).length}</span>
            </button>
          ))}
          {addingGroup ? (
            <input
              className="input input-sm"
              style={{ width: 140, borderRadius: 999 }}
              autoFocus
              placeholder="Group name"
              value={groupName}
              onChange={(e) => setGroupName(e.target.value)}
              onBlur={addGroup}
              onKeyDown={(e) => {
                if (e.key === "Enter") addGroup();
                if (e.key === "Escape") setAddingGroup(false);
              }}
            />
          ) : (
            <button className="chip chip-dashed" onClick={() => setAddingGroup(true)}>
              <Plus size={12} /> Group
            </button>
          )}
          {filter !== "all" && filter !== "favourites" && (
            <IconButton
              tip="Delete group"
              size="sm"
              danger
              onClick={() =>
                run(async () => {
                  await api.deleteGroup(filter);
                  setFilter("all");
                  await Promise.all([reloadGroups(), reloadAccounts()]);
                })
              }
            >
              <Trash2 size={13} />
            </IconButton>
          )}
        </div>
      </div>

      <div className={`accounts-layout ${active ? "with-panel" : ""}`}>
        <section className="card">
          {visible.length === 0 ? (
            accounts.length === 0 ? (
              <Empty
                icon={<Users size={20} />}
                title="No accounts yet"
                action={
                  <Button variant="primary" icon={<LogIn size={14} />} onClick={() => run(api.beginLogin)}>
                    Sign in with Roblox
                  </Button>
                }
              >
                Sign in through Roblox's own page. Your password never touches Roblox Launcher.
              </Empty>
            ) : (
              <Empty icon={<Users size={20} />} title="Nothing matches">
                Try another search or filter.
              </Empty>
            )
          ) : (
            <div className="list">
              <div className="list-head acc-grid">
                <button
                  style={{ border: 0, background: "none", padding: 0, display: "grid" }}
                  aria-label="Select all"
                  onClick={() => setChecked(allChecked ? new Set() : new Set(visible.map((a) => a.id)))}
                >
                  <Check on={allChecked} />
                </button>
                <span>Account</span>
                <span>Group</span>
                <span>Status</span>
                <span>Last played</span>
                <span />
              </div>
              {visible.map((a) => {
                const live = liveByAccount.get(a.id);
                const gi = groupIndex(a.groupId);
                const group = gi >= 0 ? groups[gi] : null;
                return (
                  <div
                    key={a.id}
                    className={`list-row clickable acc-grid ${activeId === a.id ? "selected" : ""}`}
                    onClick={() => setActiveId(activeId === a.id ? null : a.id)}
                  >
                    <button
                      style={{ border: 0, background: "none", padding: 0, display: "grid" }}
                      aria-label="Select"
                      onClick={(e) => {
                        e.stopPropagation();
                        toggle(a.id);
                      }}
                    >
                      <Check on={checked.has(a.id)} />
                    </button>
                    <div className="who">
                      {live ? (
                        <span className={`presence tone-${STATE_TONE[live.state]}`}>
                          <Avatar userId={a.userId} name={a.username} size={34} />
                        </span>
                      ) : (
                        <Avatar userId={a.userId} name={a.username} size={34} />
                      )}
                      <div className="col">
                        <span className="row gap-4">
                          <span className="t-strong truncate">{a.alias || a.displayName}</span>
                          {a.favourite && <Star size={11} fill="var(--warn)" color="var(--warn)" />}
                        </span>
                        <span className="t-3 t-mono truncate">@{a.username}</span>
                      </div>
                    </div>
                    <span className="row t-2 t-sm truncate">
                      {group ? (
                        <>
                          <span className="dot" style={{ background: groupColor(group.color, gi) }} />
                          {group.name}
                        </>
                      ) : (
                        <span className="t-3">—</span>
                      )}
                    </span>
                    <span>
                      {live ? (
                        <Status tone={STATE_TONE[live.state]}>{STATE_LABEL[live.state]}</Status>
                      ) : a.cookieValid ? (
                        <Status tone="idle">Ready</Status>
                      ) : (
                        <Status tone="bad">Sign in again</Status>
                      )}
                    </span>
                    <span className="t-3 t-sm">{relative(a.lastLaunchedAt)}</span>
                    <span className="row" style={{ justifyContent: "flex-end", gap: 2 }}>
                      {!live && a.cookieValid && (
                        <IconButton
                          tip="Launch"
                          size="sm"
                          className="reveal"
                          onClick={(e) => {
                            e.stopPropagation();
                            go("launch", { accounts: [a.id] });
                          }}
                        >
                          <Play size={13} />
                        </IconButton>
                      )}
                      <AccountMenu account={a} onCheck={() => checkSessions([a.id])} />
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {active && <Detail key={active.id} account={active} onClose={() => setActiveId(null)} onCheck={() => checkSessions([active.id])} checking={checking} />}
      </div>

      {checked.size > 0 && (
        <div className="floatbar">
          <span className="label">
            <strong>{checked.size}</strong> selected
          </span>
          <Button variant="primary" size="sm" icon={<Play size={12} fill="currentColor" />} onClick={() => go("launch", { accounts: [...checked] })}>
            Launch
          </Button>
          <Menu
            up
            trigger={(open) => (
              <Button size="sm" icon={<FolderInput size={13} />} onClick={open}>
                Move to
              </Button>
            )}
            items={[
              ...groups.map((g) => ({ label: g.name, onSelect: () => moveTo(g.id) })),
              ...(groups.length ? (["sep"] as const) : []),
              { label: "No group", onSelect: () => moveTo(null) },
            ]}
          />
          <Button size="sm" icon={<RefreshCw size={13} />} onClick={() => checkSessions([...checked])} disabled={checking}>
            Check
          </Button>
          <IconButton tip="Clear selection" size="sm" onClick={() => setChecked(new Set())}>
            <X size={14} />
          </IconButton>
        </div>
      )}

      {importing && <ImportCookie onClose={() => setImporting(false)} />}
    </div>
  );
}

function AccountMenu({ account, onCheck }: { account: Account; onCheck: () => void }) {
  const { reloadAccounts, run } = useStore();
  const [confirm, setConfirm] = useState(false);
  return (
    <>
      <Menu
        trigger={(open, isOpen) => (
          <IconButton tip="More" size="sm" className={`reveal ${isOpen ? "keep" : ""}`} onClick={open}>
            <MoreHorizontal size={15} />
          </IconButton>
        )}
        items={[
          {
            label: account.favourite ? "Remove from favourites" : "Add to favourites",
            icon: <Star size={14} />,
            onSelect: () =>
              run(async () => {
                await api.setFavourite(account.id, !account.favourite);
                await reloadAccounts();
              }),
          },
          { label: "Check session", icon: <RefreshCw size={14} />, onSelect: onCheck },
          { label: "Copy user ID", icon: <Copy size={14} />, onSelect: () => navigator.clipboard.writeText(String(account.userId)) },
          "sep",
          { label: "Remove account", icon: <Trash2 size={14} />, danger: true, onSelect: () => setConfirm(true) },
        ]}
      />
      {confirm && <ConfirmRemove account={account} onClose={() => setConfirm(false)} />}
    </>
  );
}

function ConfirmRemove({ account, onClose }: { account: Account; onClose: () => void }) {
  const { reloadAccounts, run } = useStore();
  return (
    <Modal
      title={`Remove @${account.username}?`}
      description="Its saved session, notes and settings are deleted from this PC. You can sign in again later."
      onClose={onClose}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button
            variant="danger"
            onClick={() =>
              run(async () => {
                await api.deleteAccount(account.id);
                await reloadAccounts();
                onClose();
              })
            }
          >
            Remove
          </Button>
        </>
      }
    />
  );
}

function Detail({ account, onClose, onCheck, checking }: { account: Account; onClose: () => void; onCheck: () => void; checking: boolean }) {
  const { groups, profiles, sessions, reloadAccounts, run, toast } = useStore();
  const { go } = useNav();
  const initial: AccountUpdate = {
    alias: account.alias,
    notes: account.notes,
    favourite: account.favourite,
    groupId: account.groupId,
    profileId: account.profileId,
  };
  const [form, setForm] = useState<AccountUpdate>(initial);
  useEffect(() => setForm(initial), [account.updatedAt]); // eslint-disable-line react-hooks/exhaustive-deps
  const dirty = JSON.stringify(form) !== JSON.stringify(initial);
  const live = sessions.find((s) => s.accountId === account.id && isLive(s.state));

  const save = () =>
    run(async () => {
      await api.updateAccount(account.id, form);
      await reloadAccounts();
      toast("info", "Saved");
    });

  return (
    <aside className="card detail">
      <div className="detail-head">
        <Avatar userId={account.userId} name={account.username} size={52} />
        <div className="col grow">
          <h3 className="truncate">{account.alias || account.displayName}</h3>
          <span className="t-3 t-mono truncate">@{account.username}</span>
        </div>
        <IconButton tip="Close" size="sm" onClick={onClose}>
          <X size={15} />
        </IconButton>
      </div>

      <div style={{ padding: "0 18px 16px" }}>
        <Button
          variant="primary"
          block
          icon={<Play size={13} fill="currentColor" />}
          disabled={!account.cookieValid || !!live}
          onClick={() => go("launch", { accounts: [account.id] })}
        >
          {live ? "Already running" : account.cookieValid ? "Launch" : "Sign in again to launch"}
        </Button>
      </div>

      <div className="divider" />
      <div className="card-body">
        <div className="kv">
          <div className="kv-row">
            <span>Session</span>
            <span className="row">
              {account.cookieValid ? <Status tone="ok">Valid</Status> : <Status tone="bad">Expired</Status>}
              <IconButton tip="Check now" size="sm" onClick={onCheck} disabled={checking}>
                {checking ? <Spinner /> : <RefreshCw size={12} />}
              </IconButton>
            </span>
          </div>
          <div className="kv-row">
            <span>Checked</span>
            <span className="t-2">{relative(account.lastValidatedAt)}</span>
          </div>
          <div className="kv-row">
            <span>User ID</span>
            <span className="t-mono t-2">{account.userId}</span>
          </div>
          {live && (
            <div className="kv-row">
              <span>Now</span>
              <span className="row">
                <Status tone={STATE_TONE[live.state]}>{STATE_LABEL[live.state]}</Status>
                <span className="t-3 t-sm truncate" style={{ maxWidth: 110 }}>
                  {live.targetLabel}
                </span>
              </span>
            </div>
          )}
        </div>
      </div>

      <div className="divider" />
      <div className="card-body">
        <Field label="Alias">
          <input className="input" placeholder={account.displayName} value={form.alias ?? ""} onChange={(e) => setForm({ ...form, alias: e.target.value })} />
        </Field>
        <div className="grid-2">
          <Field label="Group">
            <select className="input" value={form.groupId ?? ""} onChange={(e) => setForm({ ...form, groupId: e.target.value || null })}>
              <option value="">None</option>
              {groups.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.name}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Profile">
            <select className="input" value={form.profileId ?? ""} onChange={(e) => setForm({ ...form, profileId: e.target.value || null })}>
              <option value="">Default</option>
              {profiles.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
          </Field>
        </div>
        <Field label="Notes">
          <textarea className="input" rows={3} placeholder="Anything worth remembering" value={form.notes} onChange={(e) => setForm({ ...form, notes: e.target.value })} />
        </Field>
        {dirty && (
          <div className="row enter" style={{ justifyContent: "flex-end" }}>
            <Button variant="ghost" size="sm" onClick={() => setForm(initial)}>
              Discard
            </Button>
            <Button variant="primary" size="sm" onClick={save}>
              Save
            </Button>
          </div>
        )}
      </div>
    </aside>
  );
}

function ImportCookie({ onClose }: { onClose: () => void }) {
  const { reloadAccounts, run, toast } = useStore();
  const [cookie, setCookie] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async () => {
    setBusy(true);
    const acc = await run(() => api.importCookie(cookie));
    setBusy(false);
    setCookie("");
    if (acc) {
      toast("info", `Added @${acc.username}`);
      await reloadAccounts();
      onClose();
    }
  };

  return (
    <Modal
      title="Paste a cookie"
      description={
        <>
          Paste a <code className="t-mono">.ROBLOSECURITY</code> value from your own browser. It's checked with Roblox, then kept only in your encrypted vault.
        </>
      }
      onClose={onClose}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="primary" onClick={submit} disabled={busy || !cookie.trim()} icon={busy ? <Spinner /> : undefined}>
            Add account
          </Button>
        </>
      }
    >
      <textarea
        className="input input-mono"
        rows={5}
        autoFocus
        placeholder="_|WARNING:-DO-NOT-SHARE-THIS…"
        value={cookie}
        onChange={(e) => setCookie(e.target.value)}
        spellCheck={false}
        autoComplete="off"
      />
    </Modal>
  );
}
