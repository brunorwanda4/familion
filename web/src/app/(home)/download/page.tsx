import Link from "next/link";
import { Download, ExternalLink, Globe, Laptop, Play, Smartphone } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { buttonVariants } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { APP_VERSION, RELEASES_URL, SITE_NAME } from "@/lib/config";
import { PLATFORM_DOWNLOADS } from "@/lib/facts";
import { cn } from "@/lib/utils";

function platformIcon(id: string) {
  switch (id) {
    case "android":
      return Smartphone;
    default:
      return Laptop;
  }
}

export default function DownloadPage() {
  return (
    <div className="mx-auto w-full max-w-5xl px-4 py-12 sm:px-6 space-y-10">
      <section className="space-y-3">
        <div className="flex items-center gap-2">
          <Badge variant="outline">v{APP_VERSION}</Badge>
          <Badge variant="secondary">GitHub Releases</Badge>
        </div>
        <h1 className="font-archivo text-3xl font-bold tracking-tight text-foreground sm:text-4xl">
          Download {SITE_NAME}
        </h1>
        <p className="text-base text-muted-foreground max-w-2xl">
          Install the native GPUI desktop or mobile app for offline SQLite storage, or launch the
          WebAssembly version directly in your browser.
        </p>
      </section>

      {/* Browser / WebAssembly Card */}
      <Card className="border-primary/30">
        <CardHeader>
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Globe className="size-5 text-primary" />
              <CardTitle>Run in Browser (WebAssembly)</CardTitle>
            </div>
            <Badge>No Install</Badge>
          </div>
          <CardDescription>
            Full GPUI interface compiled to wasm32-unknown-unknown with WebGPU / WebGL2 rendering.
          </CardDescription>
        </CardHeader>
        <CardFooter className="flex flex-wrap gap-3">
          <Link href="/app" className={cn(buttonVariants({ size: "sm" }))}>
            <Play className="size-4" />
            <span>Open /app</span>
          </Link>
        </CardFooter>
      </Card>

      <Separator />

      {/* Native Platform Cards */}
      <section className="grid gap-4 sm:grid-cols-2">
        {PLATFORM_DOWNLOADS.map((platform) => {
          const Icon = platformIcon(platform.id);
          return (
            <Card key={platform.id} className="flex flex-col justify-between">
              <CardHeader>
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Icon className="size-5 text-primary" />
                    <CardTitle className="text-base">{platform.name}</CardTitle>
                  </div>
                  <Badge variant="outline" className="font-mono text-[10px]">
                    {platform.target}
                  </Badge>
                </div>
                <CardDescription className="font-mono text-xs pt-1">
                  {platform.artifact}
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-2 text-sm text-muted-foreground">
                <p>{platform.notes}</p>
                <p className="text-xs">
                  <strong className="text-foreground">Requirements:</strong> {platform.requirements}
                </p>
              </CardContent>
              <CardFooter>
                <a
                  href={RELEASES_URL}
                  target="_blank"
                  rel="noopener noreferrer"
                  className={cn(buttonVariants({ variant: "outline", size: "sm" }))}
                >
                  <Download className="size-4" />
                  <span>Get from Releases</span>
                  <ExternalLink className="size-3.5" />
                </a>
              </CardFooter>
            </Card>
          );
        })}
      </section>
    </div>
  );
}
