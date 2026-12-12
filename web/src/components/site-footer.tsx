import Link from "next/link";
import { brand } from "@/config/brand";

export function SiteFooter() {
  return (
    <footer className="mt-auto border-t">
      <div className="mx-auto flex max-w-5xl flex-col gap-4 px-4 py-8 text-sm text-muted-foreground sm:flex-row sm:items-center sm:justify-between sm:px-6">
        <p>
          Made by{" "}
          <a
            href={brand.author.url}
            className="font-medium text-foreground underline-offset-4 hover:underline"
          >
            {brand.author.name}
          </a>
          . Free and open source under the{" "}
          <a href={brand.repo.licenseUrl} className="underline underline-offset-4">
            MIT License
          </a>
          .
        </p>
        <nav aria-label="Footer">
          <ul className="flex flex-wrap gap-x-4 gap-y-2">
            <li>
              <Link href="/setup" className="underline-offset-4 hover:underline">
                Setup guide
              </Link>
            </li>
            <li>
              <Link href="/changelog" className="underline-offset-4 hover:underline">
                Changelog
              </Link>
            </li>
            <li>
              <Link href="/privacy" className="underline-offset-4 hover:underline">
                Privacy
              </Link>
            </li>
            <li>
              <a href={brand.repo.url} className="underline-offset-4 hover:underline">
                GitHub
              </a>
            </li>
          </ul>
        </nav>
      </div>
    </footer>
  );
}
