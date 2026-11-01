import type { ReactNode } from "react";

export interface PageHeaderProps {
  title: string;
  hint?: string;
  children?: ReactNode;
}

/** 每页顶部 48px 页头：左侧标题 + 右侧快捷操作 */
export function PageHeader({ title, hint, children }: PageHeaderProps) {
  return (
    <header className="flex h-12 shrink-0 items-center gap-3 border-b border-line bg-bg-surface/60 px-4">
      <div className="flex min-w-0 items-baseline gap-2">
        <h1 className="text-body font-semibold tracking-tight text-fg">{title}</h1>
        {hint ? <span className="truncate text-tiny text-fg-subtle">{hint}</span> : null}
      </div>
      <div className="ml-auto flex shrink-0 items-center gap-2">{children}</div>
    </header>
  );
}
