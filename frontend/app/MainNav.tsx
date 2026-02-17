"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";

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
          <Link key={item.href} href={item.href} className={`nav-item ${active ? "nav-active" : ""}`}>
            {item.label}
          </Link>
        );
      })}
    </nav>
  );
}
