import * as React from "react";

import { cn } from "@/lib/utils";

type ButtonVariant = "default" | "secondary" | "outline" | "ghost" | "destructive";
type ButtonSize = "default" | "sm" | "lg";

const buttonVariantClass: Record<ButtonVariant, string> = {
  default: "ui-button-default",
  secondary: "ui-button-secondary",
  outline: "ui-button-outline",
  ghost: "ui-button-ghost",
  destructive: "ui-button-destructive"
};

const buttonSizeClass: Record<ButtonSize, string> = {
  default: "ui-button-default-size",
  sm: "ui-button-sm",
  lg: "ui-button-lg"
};

export function buttonVariants({
  variant = "default",
  size = "default",
  className
}: {
  variant?: ButtonVariant;
  size?: ButtonSize;
  className?: string;
} = {}): string {
  return cn("ui-button", buttonVariantClass[variant], buttonSizeClass[size], className);
}

export type ButtonProps = React.ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant;
  size?: ButtonSize;
};

const Button = React.forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  { className, variant = "default", size = "default", type = "button", ...props },
  ref
) {
  return <button ref={ref} type={type} className={buttonVariants({ variant, size, className })} {...props} />;
});

export { Button };
