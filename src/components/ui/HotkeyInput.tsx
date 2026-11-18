import { Keyboard } from "lucide-react";
import { useRef, useState, type KeyboardEvent } from "react";
import { BEHAVIOR } from "@/lib/strings";
import { cn } from "@/lib/utils";

export interface HotkeyInputProps {
  label?: string;
  /** 规范热键字符串，如 "Alt+Q"、"Ctrl+Shift+`" */
  value: string;
  disabled?: boolean;
  /** 录制成功后回调，传入规范化后的字符串 */
  onChange: (next: string) => void;
}

/**
 * e.code → 规范主键名；键名与后端 parse_key 的约定一一对应，两边不能单边改。
 * 字母（KeyX）/ 数字（DigitX）/ F1~F24 由前缀单独解析，不进这张表。
 */
const KEY_NAMES: Record<string, string> = {
  Space: "Space",
  Enter: "Enter",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  PageUp: "PageUp",
  PageDown: "PageDown",
  Home: "Home",
  End: "End",
  Insert: "Insert",
  Delete: "Delete",
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
};

/** 解析按键事件的规范主键名；修饰键单独按返回 null（等待主键），识别不了的键也返回 null */
function mainKeyOf(code: string): string | null {
  if (code.startsWith("Key")) {
    return code.slice(3); // "KeyQ" → "Q"
  }
  if (code.startsWith("Digit")) {
    return code.slice(5); // "Digit1" → "1"
  }
  if (/^F\d{1,2}$/.test(code)) {
    return code; // F1~F24
  }
  return KEY_NAMES[code] ?? null;
}

/** 拼规范字符串；修饰键顺序固定 Ctrl+Shift+Alt+Win，与 hint 示例一致 */
function combine(ctrl: boolean, shift: boolean, alt: boolean, win: boolean, key: string): string {
  return [ctrl && "Ctrl", shift && "Shift", alt && "Alt", win && "Win", key]
    .filter(Boolean)
    .join("+");
}

export function HotkeyInput({ label, value, disabled = false, onChange }: HotkeyInputProps) {
  const [recording, setRecording] = useState(false);
  const [warn, setWarn] = useState(false);
  const warnTimer = useRef<number | null>(null);

  const stop = (reset: boolean) => {
    setRecording(false);
    setWarn(false);
    if (reset && warnTimer.current) {
      window.clearTimeout(warnTimer.current);
      warnTimer.current = null;
    }
  };

  const flashWarn = () => {
    setWarn(true);
    if (warnTimer.current) window.clearTimeout(warnTimer.current);
    warnTimer.current = window.setTimeout(() => setWarn(false), 1500);
  };

  // 录制中捕获按键；Esc/Backspace 取消，Tab 无修饰键放行给焦点，
  // 其余可识别的组合转成规范字符串立即提交。
  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    if (e.key === "Escape" || e.key === "Backspace") {
      e.preventDefault();
      stop(false);
      return;
    }
    if (e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.metaKey) {
      return; // 不拦截，让焦点移走，onBlur 会收尾
    }
    e.preventDefault();

    if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) {
      return; // 只按了修饰键，等主键
    }
    const key = mainKeyOf(e.code);
    if (!key) {
      flashWarn();
      return;
    }
    const hasMod = e.ctrlKey || e.altKey || e.shiftKey || e.metaKey;
    if (!hasMod && !/^F\d{1,2}$/.test(key)) {
      // 全局热键单按普通键会拦住正常打字，要求带修饰键；F 键允许单按
      flashWarn();
      return;
    }
    onChange(combine(e.ctrlKey, e.shiftKey, e.altKey, e.metaKey, key));
    stop(false);
  };

  const inputId = label ? `hk-${label}` : undefined;
  const tip = warn ? BEHAVIOR.selectionHotkeyNeedMod : BEHAVIOR.selectionHotkeyRecording;

  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      {label ? (
        <label htmlFor={inputId} className="text-tiny font-medium text-fg-muted">
          {label}
        </label>
      ) : null}

      <button
        type="button"
        id={inputId}
        disabled={disabled}
        aria-label={label}
        onClick={() => setRecording(true)}
        onBlur={() => stop(false)}
        onKeyDown={onKeyDown}
        className={cn(
          "flex h-8 min-h-[calc(32px*var(--font-scale,1))] items-center gap-1.5 px-2.5",
          "rounded-control border bg-bg-base text-body",
          "transition-colors duration-120",
          disabled && "cursor-not-allowed text-fg-subtle",
          recording
            ? warn
              ? "border-danger/60 text-danger"
              : "border-accent/70 text-accent"
            : "border-line hover:border-line-strong focus-visible:border-accent/70",
        )}
      >
        <Keyboard className="size-3.5 shrink-0 text-fg-subtle" strokeWidth={2} />
        <span className={cn("truncate", recording && "animate-pulse")}>
          {recording ? tip : value}
        </span>
      </button>

      <span className="text-tiny text-fg-subtle">{BEHAVIOR.selectionHotkeyHint}</span>
    </div>
  );
}
