import { describeForecast } from "./describe";
import { useForecast } from "./queries";

/** The prediction on a journey's page. Shows nothing where none applies. */
export function Forecast({ journeyId }: { journeyId: string }) {
  const forecast = useForecast(journeyId).data?.forecast;
  if (!forecast) return null;
  return (
    <section aria-label="Forecast">
      <h2 className="mb-1 font-semibold">At this pace</h2>
      {describeForecast(forecast).map((line) => (
        <p key={line} className="text-muted">
          {line}
        </p>
      ))}
      {forecast.behind && <p className="text-warning">Behind the deadline at this pace.</p>}
    </section>
  );
}
