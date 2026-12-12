import Link from "next/link";

export default function NotFound() {
  return (
    <div className="mx-auto max-w-3xl px-4 py-24 text-center sm:px-6">
      <h1 className="text-4xl font-bold tracking-tight">Page not found</h1>
      <p className="mt-4 text-muted-foreground">That page doesn’t exist.</p>
      <p className="mt-8">
        <Link href="/" className="text-brand underline underline-offset-4">
          Back to the home page
        </Link>
      </p>
    </div>
  );
}
