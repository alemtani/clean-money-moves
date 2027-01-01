/** What the server says happened since the player last acted, as it comes. */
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
