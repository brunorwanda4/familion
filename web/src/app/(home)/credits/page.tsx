import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { LICENSE_NAME, SITE_NAME } from "@/lib/config";

const LIBRARIES = [
  { name: "GPUI & GPUI Kit", layer: "Desktop / Mobile / WASM UI", role: "Hardware-accelerated Rust UI framework and component kit" },
  { name: "Actix-web & Actix-ws", layer: "Backend API", role: "HTTP REST endpoints and real-time WebSocket family hub" },
  { name: "SQLx & PostgreSQL", layer: "Database", role: "Compile-time checked queries and Row-Level Security" },
  { name: "rusqlite", layer: "Offline Storage", role: "Bundled local SQLite cache and idempotent sync queue" },
  { name: "Argon2 & jsonwebtoken", layer: "Security", role: "Password hashing and JWT session authentication" },
  { name: "Next.js & React", layer: "Website & Reports", role: "Static-export marketing site, docs, and zero-login report portal" },
  { name: "Fumadocs", layer: "Documentation", role: "MDX documentation engine and layout primitives" },
  { name: "Tailwind CSS & shadcn/ui", layer: "Web Styling", role: "Semantic theme tokens and accessible UI components" },
  { name: "Bun", layer: "JS/TS Runtime", role: "Package management, typechecking, tests, and build execution" },
];

export default function CreditsPage() {
  return (
    <div className="mx-auto w-full max-w-4xl px-4 py-12 sm:px-6 space-y-8">
      <div className="space-y-3">
        <Badge variant="outline">{LICENSE_NAME}</Badge>
        <h1 className="font-archivo text-3xl font-bold tracking-tight text-foreground sm:text-4xl">
          Open-Source Credits
        </h1>
        <p className="text-base text-muted-foreground">
          {SITE_NAME} is built on top of open-source Rust and TypeScript libraries.
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Core Dependencies</CardTitle>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Project</TableHead>
                <TableHead>Layer</TableHead>
                <TableHead>Role</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {LIBRARIES.map((lib) => (
                <TableRow key={lib.name}>
                  <TableCell className="font-medium text-foreground">{lib.name}</TableCell>
                  <TableCell>
                    <Badge variant="secondary">{lib.layer}</Badge>
                  </TableCell>
                  <TableCell className="text-muted-foreground">{lib.role}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );
}
