/** Grey shapes in place of a screen that is not there yet. */
export function LoadingSheet() {
  return (
    <div className="loading-sheet" role="status" aria-label="Loading">
      <i className="bar" />
      <div>
        <i />
        <i />
      </div>
      <i className="list" />
    </div>
  );
}
