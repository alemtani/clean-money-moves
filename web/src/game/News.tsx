/** How the last day went, in the server's words. */
export function News({ news }: { news: string[] }) {
  if (news.length === 0) return null;
  return (
    <div role="status" className="news">
      {news.map((line) => (
        <p key={line}>{line}</p>
      ))}
    </div>
  );
}
