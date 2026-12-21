using System.Globalization;
using System.Text.RegularExpressions;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;

namespace SciArk.WinUI.Controls;

/// <summary>
/// Renders a Meridian stroke icon from the SVG path strings in <c>Styles/Icons.xaml</c>.
/// <see cref="Kind"/> is the camelCase icon name (for example <c>chevronRight</c> maps to the
/// <c>IconChevronRight</c> resource). The generated strings use absolute SVG commands
/// (<c>M L H V C Q A Z</c>); they are parsed into a <see cref="PathGeometry"/> here because WinUI
/// 3 has no public Geometry.Parse helper.
/// </summary>
public sealed partial class IconView : UserControl
{
    private const string DefaultKind = "compass";
    private const double DefaultIconSize = 18.0;

    private static readonly Regex TokenPattern = new(@"[A-Za-z]|-?\d*\.?\d+", RegexOptions.Compiled);
    private static readonly Dictionary<string, Geometry> GeometryCache = new();

    public static readonly DependencyProperty KindProperty =
        DependencyProperty.Register(
            nameof(Kind),
            typeof(string),
            typeof(IconView),
            new PropertyMetadata(DefaultKind, OnKindChanged));

    public static readonly DependencyProperty IconSizeProperty =
        DependencyProperty.Register(
            nameof(IconSize),
            typeof(double),
            typeof(IconView),
            new PropertyMetadata(DefaultIconSize, OnIconSizeChanged));

    public static readonly DependencyProperty TintProperty =
        DependencyProperty.Register(
            nameof(Tint),
            typeof(Brush),
            typeof(IconView),
            new PropertyMetadata(null, OnTintChanged));

    public IconView()
    {
        InitializeComponent();
        Loaded += OnLoaded;
    }

    /// <summary>camelCase icon name, for example <c>search</c> or <c>chevronRight</c>.</summary>
    public string Kind
    {
        get => (string?)GetValue(KindProperty) ?? DefaultKind;
        set => SetValue(KindProperty, value);
    }

    /// <summary>Rendered width and height in DIPs.</summary>
    public double IconSize
    {
        get => (double)GetValue(IconSizeProperty);
        set => SetValue(IconSizeProperty, value);
    }

    /// <summary>Stroke brush; falls back to <c>InkSoftBrush</c> when null.</summary>
    public Brush? Tint
    {
        get => (Brush?)GetValue(TintProperty);
        set => SetValue(TintProperty, value);
    }

    private static void OnKindChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is IconView view)
        {
            view.ApplyKind();
        }
    }

    private static void OnIconSizeChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is IconView view)
        {
            view.ApplySize();
        }
    }

    private static void OnTintChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is IconView view)
        {
            view.ApplyTint();
        }
    }

    private void OnLoaded(object sender, RoutedEventArgs e)
    {
        ApplyKind();
        ApplySize();
        ApplyTint();
    }

    private void ApplyKind()
    {
        if (GlyphPath is null)
        {
            return;
        }

        var kind = Kind.Trim();
        if (kind.Length == 0)
        {
            GlyphPath.Data = null;
            return;
        }

        var resourceKey = "Icon" + char.ToUpperInvariant(kind[0]) + kind[1..];
        GlyphPath.Data = LookupResource(resourceKey) is string pathData && pathData.Length > 0
            ? BuildGeometry(pathData)
            : null;
    }

    private void ApplySize()
    {
        if (RootViewbox is null)
        {
            return;
        }

        var size = IconSize;
        if (double.IsNaN(size) || double.IsInfinity(size) || size < 0)
        {
            return;
        }

        RootViewbox.Width = size;
        RootViewbox.Height = size;
    }

    private void ApplyTint()
    {
        if (GlyphPath is null)
        {
            return;
        }

        var tint = Tint;
        if (tint is null && LookupResource("InkSoftBrush") is Brush fallback)
        {
            tint = fallback;
        }

        GlyphPath.Stroke = tint;
    }

    private static object? LookupResource(string key)
    {
        var app = Application.Current;
        if (app is null)
        {
            return null;
        }

        return app.Resources.TryGetValue(key, out var value) ? value : null;
    }

    /// <summary>
    /// Parses the absolute SVG path subset used by <c>platforms/shared/icons.json</c>:
    /// <c>M L H V C Q A Z</c> (uppercase). Results are cached by path string.
    /// </summary>
    private static Geometry? BuildGeometry(string pathData)
    {
        if (GeometryCache.TryGetValue(pathData, out var cached))
        {
            return cached;
        }

        var tokens = new List<string>();
        foreach (Match match in TokenPattern.Matches(pathData))
        {
            tokens.Add(match.Value);
        }

        var geometry = new PathGeometry();
        PathFigure? figure = null;
        var command = '\0';
        var index = 0;
        double cx = 0, cy = 0, sx = 0, sy = 0;

        double Next() =>
            index < tokens.Count && double.TryParse(tokens[index++], NumberStyles.Float, CultureInfo.InvariantCulture, out var value)
                ? value
                : 0;

        while (index < tokens.Count)
        {
            var token = tokens[index];
            var isCommand = token.Length == 1 && char.IsLetter(token[0]);
            if (isCommand)
            {
                command = char.ToUpperInvariant(token[0]);
                index++;
            }
            else if (command == '\0' || command == 'Z')
            {
                index++;
                continue;
            }

            switch (command)
            {
                case 'M':
                {
                    var x = Next();
                    var y = Next();
                    figure = new PathFigure
                    {
                        StartPoint = new Point(x, y),
                        IsClosed = false,
                        IsFilled = false
                    };
                    geometry.Figures.Add(figure);
                    cx = sx = x;
                    cy = sy = y;
                    // Extra coordinate pairs after M are implicit line-tos.
                    command = 'L';
                    break;
                }
                case 'L':
                {
                    if (figure is null) { command = '\0'; break; }
                    var x = Next();
                    var y = Next();
                    figure.Segments.Add(new LineSegment { Point = new Point(x, y) });
                    cx = x;
                    cy = y;
                    break;
                }
                case 'H':
                {
                    if (figure is null) { command = '\0'; break; }
                    var x = Next();
                    figure.Segments.Add(new LineSegment { Point = new Point(x, cy) });
                    cx = x;
                    break;
                }
                case 'V':
                {
                    if (figure is null) { command = '\0'; break; }
                    var y = Next();
                    figure.Segments.Add(new LineSegment { Point = new Point(cx, y) });
                    cy = y;
                    break;
                }
                case 'C':
                {
                    if (figure is null) { command = '\0'; break; }
                    var x1 = Next();
                    var y1 = Next();
                    var x2 = Next();
                    var y2 = Next();
                    var x = Next();
                    var y = Next();
                    figure.Segments.Add(new BezierSegment
                    {
                        Point1 = new Point(x1, y1),
                        Point2 = new Point(x2, y2),
                        Point3 = new Point(x, y)
                    });
                    cx = x;
                    cy = y;
                    break;
                }
                case 'Q':
                {
                    if (figure is null) { command = '\0'; break; }
                    var x1 = Next();
                    var y1 = Next();
                    var x = Next();
                    var y = Next();
                    figure.Segments.Add(new QuadraticBezierSegment
                    {
                        Point1 = new Point(x1, y1),
                        Point2 = new Point(x, y)
                    });
                    cx = x;
                    cy = y;
                    break;
                }
                case 'A':
                {
                    if (figure is null) { command = '\0'; break; }
                    var rx = Next();
                    var ry = Next();
                    var rotation = Next();
                    var isLargeArc = Next() != 0;
                    var sweep = Next() != 0;
                    var x = Next();
                    var y = Next();
                    if (rx <= 0 || ry <= 0)
                    {
                        figure.Segments.Add(new LineSegment { Point = new Point(x, y) });
                    }
                    else
                    {
                        figure.Segments.Add(new ArcSegment
                        {
                            Point = new Point(x, y),
                            Size = new Size(rx, ry),
                            RotationAngle = rotation,
                            IsLargeArc = isLargeArc,
                            SweepDirection = sweep ? SweepDirection.Clockwise : SweepDirection.Counterclockwise
                        });
                    }
                    cx = x;
                    cy = y;
                    break;
                }
                case 'Z':
                    if (figure is not null)
                    {
                        figure.IsClosed = true;
                    }
                    cx = sx;
                    cy = sy;
                    break;
                default:
                    index++;
                    break;
            }

            // Consume an implicit repeat of the current command only when a plain number follows.
            if (command != 'Z' && index < tokens.Count)
            {
                var next = tokens[index];
                if (next.Length == 1 && char.IsLetter(next[0]))
                {
                    continue;
                }
            }
        }

        GeometryCache[pathData] = geometry;
        return geometry;
    }
}
