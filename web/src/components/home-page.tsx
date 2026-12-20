import Link from "next/link";
import {
  ArrowRight,
  BookOpen,
  Download,
  Globe,
  Layers,
  Play,
  RefreshCw,
  ShieldCheck,
  Wallet,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { buttonVariants } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { APP_VERSION, SITE_DESCRIPTION, SITE_NAME } from "@/lib/config";
import { PROJECT_FACTS } from "@/lib/facts";
import { cn } from "@/lib/utils";

const FEATURES = [
  {
    icon: Layers,
    badge: "Isolation",
    title: "Dual Scopes (Personal & Family)",
    description:
      "Keep private PERSONAL accounts strictly separated from shared FAMILY ledgers, enforced with PostgreSQL Row-Level Security (RLS).",
  },
  {
    icon: Wallet,
    badge: "Custody",
    title: "Custody Wallets & Handovers",
    description:
      "Track who holds physical cash, Mobile Money (MoMo), or Bank balances. Log custodian-to-custodian handovers without distorting net expenses.",
  },
  {
    icon: ShieldCheck,
    badge: "Zero-Login",
    title: "Mother's Summary Report",
    description:
      "Share a tokenized web report link so elders can review inflows, expenses, and who holds remaining cash in seconds—no password required.",
  },
  {
    icon: Globe,
    badge: "en / rw",
    title: "Bilingual by Design",
    description:
      "Centralized English and Kinyarwanda translations shared across the Rust GPUI app, REST API error responses, and web reports.",
  },
  {
    icon: RefreshCw,
    badge: "Offline-First",
    title: "SQLite Cache & Sync Queue",
    description:
      "Record expenses in offline markets. Mutations persist locally in SQLite and synchronize idempotently when connectivity returns.",
  },
  {
    icon: Play,
    badge: "Cross-Platform",
    title: "Native GPUI + WebAssembly",
    description:
      "Single Rust UI codebase running natively on Windows, Linux, macOS, and Android, plus directly in the browser via WebAssembly at /app.",
  },
];

const WORKFLOW_STEPS = [
  {
    step: "01",
    title: "Separate Personal & Family Scopes",
    detail:
      "Create your private personal ledger alongside one or more multi-tenant family ledgers with 4-character invite codes.",
  },
  {
    step: "02",
    title: "Assign Custody & Record Offline",
    detail:
      "Every franc lives in a named Cash, MoMo, or Bank custody wallet. Log income, expenses, or handovers even without internet.",
  },
  {
    step: "03",
    title: "Share Zero-Login Reports",
    detail:
      "Generate a read-only report token for family elders or review live project, loan, and birthday reminders across devices.",
  },
];

export function HomePage() {
  return (
    <div className="mx-auto w-full max-w-6xl px-4 py-12 sm:px-6 sm:py-16 space-y-16">
      {/* Hero */}
      <section className="space-y-6 text-center max-w-3xl mx-auto">
        <div className="flex items-center justify-center gap-2">
          <Badge variant="outline">v{APP_VERSION}</Badge>
          <Badge variant="secondary">English &amp; Kinyarwanda</Badge>
        </div>

        <h1 className="font-archivo text-4xl font-bold tracking-tight text-foreground sm:text-5xl">
          {SITE_NAME}: Clear accountability for family &amp; personal money.
        </h1>

        <p className="text-base text-muted-foreground sm:text-lg leading-relaxed">
          {SITE_DESCRIPTION}
        </p>

        <div className="flex flex-wrap items-center justify-center gap-3 pt-2">
          <Link href="/app" className={cn(buttonVariants({ size: "lg" }))}>
            <Play className="size-4" />
            <span>Open Web App</span>
          </Link>
          <Link
            href="/download"
            className={cn(buttonVariants({ variant: "outline", size: "lg" }))}
          >
            <Download className="size-4" />
            <span>Download Native</span>
          </Link>
          <Link
            href="/docs"
            className={cn(buttonVariants({ variant: "ghost", size: "lg" }))}
          >
            <BookOpen className="size-4" />
            <span>Read Docs</span>
          </Link>
        </div>
      </section>

      {/* Facts Strip */}
      <section className="grid grid-cols-2 gap-4 sm:grid-cols-4">
        {PROJECT_FACTS.map((fact) => (
          <Card key={fact.label}>
            <CardHeader className="pb-2">
              <CardDescription>{fact.label}</CardDescription>
              <CardTitle className="font-archivo text-2xl">{fact.value}</CardTitle>
            </CardHeader>
            <CardContent className="text-xs text-muted-foreground">{fact.detail}</CardContent>
          </Card>
        ))}
      </section>

      <Separator />

      {/* Feature Grid */}
      <section className="space-y-6">
        <div className="space-y-2">
          <h2 className="font-archivo text-2xl font-bold tracking-tight text-foreground sm:text-3xl">
            Built for real family custody
          </h2>
          <p className="text-sm text-muted-foreground max-w-2xl">
            Designed to eliminate confusion between personal funds, custodian cash-in-hand, and
            shared family projects.
          </p>
        </div>

        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {FEATURES.map((feature) => {
            const Icon = feature.icon;
            return (
              <Card key={feature.title} className="flex flex-col">
                <CardHeader>
                  <div className="flex items-center justify-between gap-2 pb-1">
                    <Icon className="size-5 text-primary" />
                    <Badge variant="secondary">{feature.badge}</Badge>
                  </div>
                  <CardTitle className="text-base">{feature.title}</CardTitle>
                </CardHeader>
                <CardContent className="text-sm text-muted-foreground leading-relaxed">
                  {feature.description}
                </CardContent>
              </Card>
            );
          })}
        </div>
      </section>

      <Separator />

      {/* How It Works */}
      <section className="space-y-6">
        <div className="flex flex-col gap-2 sm:flex-row sm:items-end sm:justify-between">
          <div>
            <h2 className="font-archivo text-2xl font-bold tracking-tight text-foreground sm:text-3xl">
              How {SITE_NAME} works
            </h2>
            <p className="text-sm text-muted-foreground">
              From offline market entries to elder-friendly summaries.
            </p>
          </div>
          <Link
            href="/docs/features"
            className={cn(buttonVariants({ variant: "link", size: "sm" }), "px-0")}
          >
            <span>Explore full workflow</span>
            <ArrowRight className="size-3.5" />
          </Link>
        </div>

        <div className="grid gap-4 sm:grid-cols-3">
          {WORKFLOW_STEPS.map((item) => (
            <Card key={item.step}>
              <CardHeader>
                <span className="font-mono text-xs font-semibold text-primary">
                  STEP {item.step}
                </span>
                <CardTitle className="text-base">{item.title}</CardTitle>
              </CardHeader>
              <CardContent className="text-sm text-muted-foreground leading-relaxed">
                {item.detail}
              </CardContent>
            </Card>
          ))}
        </div>
      </section>
    </div>
  );
}
