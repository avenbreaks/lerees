import type { Metadata } from "next";

import MainNav from "./MainNav";

import "./globals.css";

export const metadata: Metadata = {
  title: "lerees",
  description: "Local Dev Productivity Dashboard"
};

export default function RootLayout({
  children
}: Readonly<{
  children: React.ReactNode;
}>) {
  const apiBase = process.env.NEXT_PUBLIC_API_BASE || "http://127.0.0.1:4000";

  return (
    <html lang="en">
      <body>
        <div className="app-root">
          <header className="shell-header">
            <div className="shell-inner">
              <div className="brand">
                <span className="brand-dot" />
                <div>
                  <p className="brand-name">lerees</p>
                  <p className="brand-sub">local dev dashboard</p>
                </div>
              </div>
              <p className="shell-api mono">api: {apiBase}</p>
            </div>
            <div className="shell-inner">
              <MainNav />
            </div>
          </header>
          <main className="content">{children}</main>
        </div>
      </body>
    </html>
  );
}
