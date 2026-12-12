import Image from "next/image";
import Link from "next/link";
import { brand } from "@/config/brand";

const links = [
  { href: "/setup", label: "Setup guide" },
  { href: "/changelog", label: "Changelog" },
  { href: "/privacy", label: "Privacy" },
] as const;

export function SiteHeader() {
  return (
    <header className="border-b">
      <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-x-6 gap-y-2 px-4 py-3 sm:px-6">
        <Link
          href="/"
          className="flex items-center gap-2 rounded-md text-lg font-semibold focus-visible:ring-3 focus-visible:ring-ring/60 focus-visible:outline-none"
        >
          <Image src="/icon.svg" alt="" width={28} height={28} unoptimized loading="eager" />
          {brand.name}
        </Link>
        <nav aria-label="Main">
          <ul className="flex flex-wrap items-center gap-x-1 text-sm">
            {links.map((link) => (
              <li key={link.href}>
                <Link
                  href={link.href}
                  className="inline-flex min-h-10 items-center rounded-md px-3 text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/60 focus-visible:outline-none"
                >
                  {link.label}
                </Link>
              </li>
            ))}
            <li>
              <a
                href={brand.repo.url}
                className="inline-flex min-h-10 items-center rounded-md px-3 text-muted-foreground hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/60 focus-visible:outline-none"
              >
                GitHub
              </a>
            </li>
          </ul>
        </nav>
      </div>
    </header>
  );
}
