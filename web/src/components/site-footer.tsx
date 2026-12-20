import Link from "next/link";
import { Separator } from "@/components/ui/separator";
import { APP_VERSION, AUTHOR_NAME, LICENSE_NAME, RELEASES_URL, REPO_URL, SITE_NAME } from "@/lib/config";

export function SiteFooter() {
  return (
    <footer className="mt-auto border-t border-border bg-background">
      <div className="mx-auto max-w-6xl px-4 py-8 sm:px-6">
        <div className="flex flex-col gap-6 sm:flex-row sm:items-center sm:justify-between">
          <div className="space-y-1">
            <p className="font-archivo text-sm font-semibold text-foreground">
              {SITE_NAME} <span className="text-muted-foreground font-normal">v{APP_VERSION}</span>
            </p>
            <p className="text-xs text-muted-foreground">
              Built by {AUTHOR_NAME} · Licensed under {LICENSE_NAME}
            </p>
          </div>

          <nav className="flex flex-wrap items-center gap-x-5 gap-y-2 text-sm text-muted-foreground">
            <Link href="/docs" className="hover:text-foreground transition-colors">
              Docs
            </Link>
            <Link href="/download" className="hover:text-foreground transition-colors">
              Download
            </Link>
            <Link href="/about" className="hover:text-foreground transition-colors">
              About
            </Link>
            <Link href="/credits" className="hover:text-foreground transition-colors">
              Credits
            </Link>
            <Link href="/app" className="hover:text-foreground transition-colors">
              Open App
            </Link>
            <Separator orientation="vertical" className="hidden h-4 sm:block" />
            <a
              href={RELEASES_URL}
              target="_blank"
              rel="noopener noreferrer"
              className="hover:text-foreground transition-colors"
            >
              Releases
            </a>
            <a
              href={REPO_URL}
              target="_blank"
              rel="noopener noreferrer"
              className="hover:text-foreground transition-colors"
            >
              GitHub
            </a>
          </nav>
        </div>
      </div>
    </footer>
  );
}
