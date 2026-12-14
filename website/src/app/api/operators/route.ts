import { fetchCoreOperators } from "@/lib/githubOperators";

export const revalidate = 30;

export async function GET() {
  const operators = await fetchCoreOperators();
  return Response.json(operators, {
    headers: { "Cache-Control": "public, s-maxage=30, stale-while-revalidate=60" },
  });
}
