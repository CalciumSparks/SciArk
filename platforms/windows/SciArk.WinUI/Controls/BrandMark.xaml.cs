using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace SciArk.WinUI.Controls;

/// <summary>
/// The SciArk Meridian brand mark: a rounded Primary tile with two sails and a crest wave,
/// drawn on a 24x24 grid and scaled to <see cref="MarkSize"/>.
/// </summary>
public sealed partial class BrandMark : UserControl
{
    private const double DefaultMarkSize = 28.0;

    public static readonly DependencyProperty MarkSizeProperty =
        DependencyProperty.Register(
            nameof(MarkSize),
            typeof(double),
            typeof(BrandMark),
            new PropertyMetadata(DefaultMarkSize, OnMarkSizeChanged));

    public BrandMark()
    {
        InitializeComponent();
        Loaded += OnLoaded;
    }

    /// <summary>Rendered width and height in DIPs.</summary>
    public double MarkSize
    {
        get => (double)GetValue(MarkSizeProperty);
        set => SetValue(MarkSizeProperty, value);
    }

    private static void OnMarkSizeChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is BrandMark mark)
        {
            mark.ApplySize();
        }
    }

    private void OnLoaded(object sender, RoutedEventArgs e)
    {
        ApplySize();
    }

    private void ApplySize()
    {
        if (RootViewbox is null)
        {
            return;
        }

        var size = MarkSize;
        if (double.IsNaN(size) || double.IsInfinity(size) || size < 0)
        {
            return;
        }

        RootViewbox.Width = size;
        RootViewbox.Height = size;
    }
}
