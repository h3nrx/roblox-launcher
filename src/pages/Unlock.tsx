import { useState, type FormEvent } from "react";
import { CircleAlert } from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { VaultStatus } from "../lib/types";
import { Button, Field, Logo, Switch } from "../components/ui";

export function Unlock({ status, onReady }: { status: VaultStatus; onReady: (s: VaultStatus) => void }) {
  const creating = !status.exists;
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [usePassword, setUsePassword] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const needsPassword = creating ? usePassword : status.passwordProtected;

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    if (creating && usePassword) {
      if (password.length < 8) return setError("Use at least 8 characters.");
      if (password !== confirm) return setError("Passwords don't match.");
    }
    setBusy(true);
    try {
      const pw = needsPassword ? password : null;
      onReady(creating ? await api.vaultCreate(pw) : await api.vaultUnlock(pw));
    } catch (err) {
      setError(errorMessage(err));
      setPassword("");
      setConfirm("");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="unlock">
      <div className="aurora" />
      <div className="stars" />
      <form className="unlock-card" onSubmit={submit}>
        <div className="head">
          <div className="logo-halo">
            <Logo size={28} />
          </div>
          <h1 className="t-title">{creating ? "Set up your vault" : "Welcome back"}</h1>
          <p>
            {creating
              ? "Your accounts are encrypted on this PC and protected by your Windows sign-in."
              : status.passwordProtected
                ? "Enter your master password to unlock your accounts."
                : "Your accounts are protected by your Windows sign-in."}
          </p>
        </div>

        {creating && (
          <label className="switch-row">
            <span className="grow col">
              <span className="t-strong">Master password</span>
              <span className="t-3 t-sm">Adds a second lock on top of Windows.</span>
            </span>
            <Switch checked={usePassword} onChange={setUsePassword} />
          </label>
        )}

        {needsPassword && (
          <Field>
            <input
              className="input"
              style={{ height: 40 }}
              type="password"
              placeholder="Master password"
              autoFocus
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              autoComplete={creating ? "new-password" : "current-password"}
            />
          </Field>
        )}
        {creating && usePassword && (
          <Field hint="There's no recovery. If you forget it, you'll sign in to each account again.">
            <input
              className="input"
              style={{ height: 40 }}
              type="password"
              placeholder="Confirm password"
              value={confirm}
              onChange={(e) => setConfirm(e.target.value)}
              autoComplete="new-password"
            />
          </Field>
        )}

        {error && (
          <div className="form-error">
            <CircleAlert size={14} />
            {error}
          </div>
        )}
        <Button variant="primary" size="lg" type="submit" disabled={busy} block>
          {busy ? "Unlocking…" : creating ? "Create vault" : "Unlock"}
        </Button>
      </form>
    </div>
  );
}
