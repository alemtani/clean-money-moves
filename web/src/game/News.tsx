/** How the last day's report went, in the server's words. */
export function News({ news }: { news: string | null }) {
  return (
    news !== null && (
      <p role="status" className="news">
        {news}
      </p>
    )
  );
}
