import { useState } from "react";
import { PageHeader } from "@/components/PageHeader";
import { SETTINGS } from "@/lib/strings";
import { cn } from "@/lib/utils";
import { Appearance } from "./Appearance";
import { Backends } from "./Backends";
import { Behavior } from "./Behavior";
import { CustomPlatforms } from "./CustomPlatforms";
import { AgentBridge } from "./AgentBridge";
import { Help } from "./Help";
import { Logs } from "./Logs";
import { Prompts } from "./Prompts";

export interface SettingsPageProps {
  hint: string;
}

type SectionKey =
  | "backends"
  | "platforms"
  | "prompts"
  | "appearance"
  | "behavior"
  | "agent"
  | "logs"
  | "help";

const SECTIONS: { key: SectionKey; label: string }[] = [
  { key: "backends", label: SETTINGS.backends },
  { key: "platforms", label: SETTINGS.platforms },
  { key: "prompts", label: SETTINGS.prompts },
  { key: "appearance", label: SETTINGS.appearance },
  { key: "behavior", label: SETTINGS.behavior },
  { key: "agent", label: SETTINGS.agent },
  { key: "logs", label: SETTINGS.logs },
  { key: "help", label: SETTINGS.help },
];

/** 设置页：左侧二级导航 + 右侧分区内容 */
export function SettingsPage({ hint }: SettingsPageProps) {
  const [section, setSection] = useState<SectionKey>("backends");

  return (
    <>
      <PageHeader title="设置" hint={hint} />

      <div className="flex min-h-0 flex-1">
        {/* 导航宽度跟着字号走，130% 时「提示词与质量」这类标签不至于折行 */}
        <nav className="flex w-[calc(132px*var(--font-scale,1))] shrink-0 flex-col gap-0.5 border-r border-line bg-bg-surface/50 p-2">
          {SECTIONS.map((s) => (
            <button
              key={s.key}
              type="button"
              onClick={() => setSection(s.key)}
              className={cn(
                "rounded-control px-2.5 py-1.5 text-left text-tiny transition-colors duration-120",
                s.key === section
                  ? "bg-accent/12 font-medium text-fg"
                  : "text-fg-muted hover:bg-bg-hover hover:text-fg",
              )}
            >
              {s.label}
            </button>
          ))}
        </nav>

        <div
          className={cn(
            "min-h-0 min-w-0 flex-1",
            section === "logs" ? "overflow-hidden p-3" : "overflow-auto p-4",
          )}
        >
          {section === "backends" ? <Backends /> : null}
          {section === "platforms" ? <CustomPlatforms /> : null}
          {section === "prompts" ? <Prompts /> : null}
          {section === "appearance" ? <Appearance /> : null}
          {section === "behavior" ? <Behavior /> : null}
          {section === "agent" ? <AgentBridge /> : null}
          {section === "logs" ? <Logs /> : null}
          {section === "help" ? <Help /> : null}
        </div>
      </div>
    </>
  );
}
