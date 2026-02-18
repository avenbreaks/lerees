import * as React from "react";

import { cn } from "@/lib/utils";

type BadgeVariant = "default" | "muted" | "success" | "warning" | "destructive" | "outline";

const badgeVariantClass: Record<BadgeVariant, string> = {
  default: "ui-badge-default",
  muted: "ui-badge-muted",
  success: "ui-badge-success",
  warning: "ui-badge-warning",
  destructive: "ui-badge-destructive",
  outline: "ui-badge-outline"
};

export function badgeVariants({
  variant = "default",
  className
}: {
  variant?: BadgeVariant;
  className?: string;
} = {}): string {
  return cn("ui-badge", badgeVariantClass[variant], className);
}

export type BadgeProps = React.HTMLAttributes<HTMLSpanElement> & {
  variant?: BadgeVariant;
};

export function Badge({ className, variant = "default", ...props }: BadgeProps) {
  return <span className={badgeVariants({ variant, className })} {...props} />;
}
