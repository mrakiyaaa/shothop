import type { Metadata } from "next";
import { brand } from "@/config/brand";

export const metadata: Metadata = {
  title: "Privacy",
  description:
    "ShotHop has no accounts, no cloud and no telemetry. Your screenshots go from your phone to your PC and never leave it.",
  alternates: { canonical: "/privacy" },
};

const points = [
  {
    title: "No accounts",
    text: "There's nothing to sign up for or sign in to. ShotHop doesn't know who you are.",
  },
  {
    title: "No cloud",
    text: "Screenshots travel from your phone to your PC over your USB cable or your own Wi-Fi, directly. They never pass through a server, ours or anyone else's.",
  },
  {
    title: "Screenshots never leave your PC",
    text: "ShotHop puts each screenshot on your clipboard and, if you want, saves a copy in your Pictures folder. Nothing is uploaded.",
  },
  {
    title: "No telemetry",
    text: "The app sends no usage statistics, crash reports or analytics.",
  },
  {
    title: "Logs stay with you",
    text: "ShotHop keeps short log files on your PC for troubleshooting. They contain no screenshots, user names or file paths, and they're only shared if you export them and attach them to a bug report yourself.",
  },
];

export default function PrivacyPage() {
  return (
    <article className="mx-auto max-w-3xl px-4 py-12 leading-relaxed sm:px-6">
      <h1 className="text-4xl font-bold tracking-tight">Privacy</h1>
      <p className="mt-4 text-lg text-muted-foreground">
        Short version: your screenshots are yours. ShotHop never sees, stores or sends them anywhere
        but your own PC.
      </p>

      <h2 className="mt-12 text-2xl font-bold tracking-tight">The app</h2>
      <ul className="mt-6 space-y-6">
        {points.map((p) => (
          <li key={p.title}>
            <h3 className="font-semibold">{p.title}</h3>
            <p className="mt-1 text-muted-foreground">{p.text}</p>
          </li>
        ))}
      </ul>

      <h2 className="mt-12 text-2xl font-bold tracking-tight">Network use</h2>
      <p className="mt-4 text-muted-foreground">
        ShotHop talks to your phone on your local network (only when you use Wi-Fi). If you turn on
        Receive from iPhone, it also listens for screenshots from your iPhone on your local network,
        accepts only devices on private network addresses that hold your pairing code, and stops
        listening when you turn it off. The only request it makes to the internet is the update
        check: it downloads a small file (latest.json) from GitHub Releases at start-up and every
        few hours. You can turn this off in Settings &gt; About. GitHub may log that request like
        any download; see{" "}
        <a
          href="https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement"
          className="text-brand underline underline-offset-4"
        >
          GitHub’s privacy statement
        </a>
        .
      </p>

      <h2 className="mt-12 text-2xl font-bold tracking-tight">This website</h2>
      <p className="mt-4 text-muted-foreground">
        This site uses no cookies, no analytics and no tracking. The download button links to the
        files on GitHub, so downloading goes through GitHub. The hosting provider keeps standard
        server logs to run the site.
      </p>

      <h2 className="mt-12 text-2xl font-bold tracking-tight">Check for yourself</h2>
      <p className="mt-4 text-muted-foreground">
        ShotHop is open source, so anyone can read exactly what it does.{" "}
        <a href={brand.repo.url} className="text-brand underline underline-offset-4">
          The code is on GitHub
        </a>
        . Questions? Open an issue there.
      </p>
    </article>
  );
}
