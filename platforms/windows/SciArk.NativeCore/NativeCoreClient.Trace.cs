using System.Collections.Generic;

namespace SciArk.NativeCore;

/// <summary>
/// M6 read-only surface: the connector registry and the project audit timeline. Writes happen
/// through `connector.record` / `run.*` and are deliberately not surfaced in the UI yet.
/// </summary>
public sealed partial class NativeCoreClient
{
    /// <summary>Static connector registry compiled into the core.</summary>
    public ConnectorRegistryResult ConnectorRegistry() =>
        Invoke<ConnectorRegistryResult>("connector.registry", new Dictionary<string, object?>());

    /// <summary>Newest-first connector audit events for one project.</summary>
    public IReadOnlyList<ConnectorEventRecord> ConnectorEvents(string projectId, int limit = 50)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["limit"] = limit,
        };
        return Invoke<ConnectorEventsResult>("connector.events", parameters).Events;
    }

    /// <summary>Newest-first timeline of runs and connector events for one project.</summary>
    public IReadOnlyList<TimelineEntryRecord> TraceTimeline(string projectId, int limit = 50)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["limit"] = limit,
        };
        return Invoke<TimelineResult>("trace.timeline", parameters).Entries;
    }
}
