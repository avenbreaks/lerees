import type { Metadata } from "next";
import Link from "next/link";

import "./globals.css";

export const metadata: Metadata = {
  title: "lerees",
  description: "Local Dev Productivity Dashboard"
};

const nav = [
  { href: "/", label: "Dashboard" },
  { href: "/services", label: "Services" },
  { href: "/logs", label: "Logs" },
  { href: "/env", label: "Env" },
  { href: "/actions", label: "Actions" }
];

export default function RootLayout({
  children
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en">
      <body>
        <header className="site-header">
          <div className="container">
            <h1>lerees</h1>
            <nav>
              {nav.map((item) => (
                <Link key={item.href} href={item.href}>
                  {item.label}
                </Link>
              ))}
            </nav>
          </div>
        </header>
        <main className="container">{children}</main>
      </body>
    </html>
  );
}
