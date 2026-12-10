// Замок с значком приложения, как в окне «Ввод пароля» Keynote (свой рисунок).
import appIcon from "../../src-tauri/icons/icon.png";

export function LockIcon() {
  return (
    <div className="pw-lock" aria-hidden>
      <svg viewBox="0 0 50 58" width="50" height="58">
        <defs>
          <linearGradient id="pw-shackle" x1="0" x2="1">
            <stop offset="0" stopColor="#8e9094" />
            <stop offset="0.35" stopColor="#f4f4f5" />
            <stop offset="0.65" stopColor="#c9cacd" />
            <stop offset="1" stopColor="#7d7f83" />
          </linearGradient>
          <linearGradient id="pw-body" x1="0" x2="1">
            <stop offset="0" stopColor="#c98e2e" />
            <stop offset="0.3" stopColor="#f2c25c" />
            <stop offset="0.7" stopColor="#e7ae45" />
            <stop offset="1" stopColor="#b97c22" />
          </linearGradient>
          <pattern id="pw-lines" width="2" height="1.6" patternUnits="userSpaceOnUse">
            <rect width="2" height="0.6" fill="rgba(120,70,0,0.12)" />
          </pattern>
        </defs>
        <path d="M11 27V17a14 14 0 0 1 28 0v10h-5.5V17a8.5 8.5 0 0 0-17 0v10z" fill="url(#pw-shackle)" stroke="rgba(0,0,0,0.25)" strokeWidth="0.5" />
        <rect x="2" y="25" width="46" height="32" rx="4" fill="url(#pw-body)" />
        <rect x="2" y="25" width="46" height="32" rx="4" fill="url(#pw-lines)" />
        <rect x="2.25" y="25.25" width="45.5" height="31.5" rx="3.8" fill="none" stroke="rgba(110,60,0,0.35)" strokeWidth="0.5" />
      </svg>
      <img className="pw-lock__badge" src={appIcon} alt="" />
    </div>
  );
}
