"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";

import { buttonVariants } from "@/components/ui/button";
import { cn } from "@/lib/utils";

const items = [
  { href: "/", label: "Dashboard" },
  { href: "/services", label: "Services" },
  { href: "/logs", label: "Logs" },
  { href: "/env", label: "Env" },
  { href: "/actions", label: "Actions" }
];

function isActive(pathname: string, href: string): boolean {
  if (href === "/") {
    return pathname === "/";
  }

  return pathname.startsWith(href);
}

export default function MainNav() {
  const pathname = usePathname();

  return (
    <nav className="shell-nav" aria-label="Primary">
      {items.map((item) => {
        const active = isActive(pathname, item.href);
        return (
          <Link
            key={item.href}
            href={item.href}
            aria-current={active ? "page" : undefined}
            className={cn(buttonVariants({ variant: active ? "secondary" : "ghost", size: "sm" }), "main-nav-link")}
          >
            {item.label}
          </Link>
        );
      })}
    </nav>
  );
}
