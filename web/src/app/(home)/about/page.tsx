import Link from "next/link";
import { ArrowRight, Code2, ExternalLink } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { buttonVariants } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { AUTHOR_GITHUB, AUTHOR_NAME, REPO_URL, SITE_NAME } from "@/lib/config";
import { PROJECT_FACTS } from "@/lib/facts";
import { cn } from "@/lib/utils";

const TIMELINE = [
  {
    phase: "01 · Domain & Bilingual Core",
    title: "Integer ledger math & centralized en/rw i18n",
    description:
      "Built crates/core-domain and crates/i18n with shared JSON translation bundles (locales/en.json, locales/rw.json) and strict PERSONAL vs. FAMILY scope rules.",
  },
  {
    phase: "02 · Backend & Offline Sync",
    title: "Actix-web API, PostgreSQL RLS & SQLite queue",
    description:
      "Implemented PostgreSQL Row-Level Security across 22 SQLx migrations, atomic custodian handovers, WebSocket broadcasts, and an offline SQLite sync queue.",
  },
  {
    phase: "03 · Unified GPUI Client",
    title: "Desktop, Android, and WebAssembly from one UI",
    description:
      "Built crates/app-gpui with GPUI + GPUI Kit for Windows, Linux, macOS, Android, and WebAssembly mounted at /app.",
  },
];

export default function AboutPage() {
  return (
    <div className="mx-auto w-full max-w-4xl px-4 py-12 sm:px-6 space-y-12">
      {/* Eyebrow & Main Heading */}
      <section className="space-y-4">
        <Badge variant="outline">About {SITE_NAME}</Badge>
        <h1 className="font-archivo text-3xl font-bold tracking-tight text-foreground sm:text-4xl">
          Why I built this
        </h1>
        <p className="text-base text-muted-foreground leading-relaxed">
          In many Rwandan and East African extended families, pooled funds for groceries, school
          fees, health insurance (<em>Mutuelle de Santé</em>), and home projects are held across
          multiple people—some in Bank accounts, some in MTN MoMo, and some as physical cash
          envelopes. Tracking those funds on paper or scattered WhatsApp messages leads to
          confusion between real expenses and cash handovers.
        </p>
        <p className="text-base text-muted-foreground leading-relaxed">
          {SITE_NAME} was built to give families clear custodial accountability without forcing
          non-technical elders to learn complex accounting tools. Custodians can log transactions
          offline in seconds, while parents can open a zero-login report link in Kinyarwanda or
          English to see what came in, what was spent, and who holds the remaining cash.
        </p>
      </section>

      {/* Key Stats Row */}
      <section className="grid grid-cols-2 gap-4 sm:grid-cols-4">
        {PROJECT_FACTS.map((fact) => (
          <Card key={fact.label}>
            <CardHeader className="pb-2">
              <CardDescription>{fact.label}</CardDescription>
              <CardTitle className="font-archivo text-xl">{fact.value}</CardTitle>
            </CardHeader>
            <CardContent className="text-xs text-muted-foreground">{fact.detail}</CardContent>
          </Card>
        ))}
      </section>

      <Separator />

      {/* Step-by-Step Timeline */}
      <section className="space-y-6">
        <h2 className="font-archivo text-2xl font-bold tracking-tight text-foreground">
          How the platform evolved
        </h2>
        <div className="space-y-4">
          {TIMELINE.map((item) => (
            <Card key={item.phase}>
              <CardHeader>
                <span className="font-mono text-xs font-semibold text-primary">{item.phase}</span>
                <CardTitle className="text-base">{item.title}</CardTitle>
              </CardHeader>
              <CardContent className="text-sm text-muted-foreground leading-relaxed">
                {item.description}
              </CardContent>
            </Card>
          ))}
        </div>
      </section>

      <Separator />

      {/* Author & Links */}
      <section className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div className="space-y-1">
          <h2 className="font-archivo text-xl font-bold text-foreground">
            Maintained by {AUTHOR_NAME}
          </h2>
          <p className="text-sm text-muted-foreground">
            Open-source Rust &amp; Next.js monorepo. Contributions and feedback are welcome.
          </p>
        </div>
        <div className="flex flex-wrap gap-3">
          <a
            href={AUTHOR_GITHUB}
            target="_blank"
            rel="noopener noreferrer"
            className={cn(buttonVariants({ variant: "outline", size: "sm" }))}
          >
            <Code2 className="size-4" />
            <span>GitHub Profile</span>
          </a>
          <a
            href={REPO_URL}
            target="_blank"
            rel="noopener noreferrer"
            className={cn(buttonVariants({ variant: "outline", size: "sm" }))}
          >
            <ExternalLink className="size-4" />
            <span>Repository</span>
          </a>
          <Link href="/docs" className={cn(buttonVariants({ size: "sm" }))}>
            <span>Read Docs</span>
            <ArrowRight className="size-4" />
          </Link>
        </div>
      </section>
    </div>
  );
}
