<?xml version="1.0" encoding="UTF-8"?>
<!--
  library-catalog-report.xsl

  Turns the Marrowgate Public Library's catalog export (fictional) into an
  HTML report: holdings grouped by language with Muenchian grouping, a loans
  table sorted by due date, and overdue rows flagged.

  Exercises: XSLT 1.0 with exsl, xsl:key and key(), Muenchian grouping with
  generate-id(), named and matched templates with modes and parameters,
  xsl:choose/when/otherwise, xsl:for-each with xsl:sort, attribute value
  templates, xsl:attribute and xsl:element, xsl:variable with result tree
  fragments, recursion, translate(), format-number with a decimal format,
  disable-output-escaping, and literal HTML with CJK and RTL text.

  Input looks like:
    <catalog generated="2026-12-01">
      <book id="b1" lang="ja" isbn="978-4-..."><title>…</title><author>…</author><copies>3</copies></book>
      <loan book="b1" member="m7" due="2026-11-20"/>
    </catalog>
-->
<xsl:stylesheet version="1.0"
    xmlns:xsl="http://www.w3.org/1999/XSL/Transform"
    xmlns:exsl="http://exslt.org/common"
    xmlns:lib="urn:example:marrowgate:library"
    xmlns="http://www.w3.org/1999/xhtml"
    extension-element-prefixes="exsl"
    exclude-result-prefixes="lib">

  <xsl:output method="xml" encoding="UTF-8" indent="yes"
      doctype-system="about:legacy-compat"
      omit-xml-declaration="yes"/>

  <xsl:strip-space elements="*"/>
  <xsl:decimal-format name="eu" decimal-separator="," grouping-separator="."/>

  <xsl:param name="today" select="'2026-12-01'"/>
  <xsl:param name="ui-lang" select="'en'"/>
  <xsl:param name="fine-per-day" select="0.25"/>

  <xsl:key name="books-by-lang" match="book" use="@lang"/>
  <xsl:key name="book-by-id" match="book" use="@id"/>
  <xsl:key name="loans-by-book" match="loan" use="@book"/>

  <!-- Language names, as a lookup table inside the stylesheet itself. -->
  <lib:languages>
    <lib:lang code="en" name="English" native="English"/>
    <lib:lang code="ja" name="Japanese" native="日本語"/>
    <lib:lang code="ko" name="Korean" native="한국어"/>
    <lib:lang code="zh-Hans" name="Chinese (Simplified)" native="简体中文"/>
    <lib:lang code="zh-Hant" name="Chinese (Traditional)" native="繁體中文"/>
    <lib:lang code="ar" name="Arabic" native="العربية" dir="rtl"/>
    <lib:lang code="he" name="Hebrew" native="עברית" dir="rtl"/>
    <lib:lang code="fr" name="French" native="Français"/>
  </lib:languages>
  <xsl:variable name="languages" select="document('')/*/lib:languages/lib:lang"/>

  <!-- ISO date to a day number, close enough for fines (30-day months). -->
  <xsl:template name="day-number">
    <xsl:param name="date"/>
    <xsl:value-of select="substring($date, 1, 4) * 360 + substring($date, 6, 2) * 30 + substring($date, 9, 2)"/>
  </xsl:template>

  <!-- Repeat a string n times, recursively: used for star ratings. -->
  <xsl:template name="repeat">
    <xsl:param name="text"/>
    <xsl:param name="n" select="0"/>
    <xsl:if test="$n &gt; 0">
      <xsl:value-of select="$text"/>
      <xsl:call-template name="repeat">
        <xsl:with-param name="text" select="$text"/>
        <xsl:with-param name="n" select="$n - 1"/>
      </xsl:call-template>
    </xsl:if>
  </xsl:template>

  <xsl:variable name="catalog" select="/catalog"/>

  <xsl:template match="/catalog">
    <html lang="{$ui-lang}">
      <head>
        <meta charset="UTF-8"/>
        <title>Marrowgate Library · Catalog report · <xsl:value-of select="@generated"/></title>
        <style>
          table { border-collapse: collapse; }
          td, th { padding: 0.25em 0.6em; border-bottom: 1px solid #ddd; }
          tr.overdue td { background: #fdecea; }
          [dir="rtl"] { text-align: right; }
        </style>
      </head>
      <body>
        <h1>Catalog report <small>(<xsl:value-of select="count(book)"/> titles, <xsl:value-of select="sum(book/copies)"/> copies)</small></h1>

        <xsl:for-each select="book[generate-id() = generate-id(key('books-by-lang', @lang)[1])]">
          <xsl:sort select="count(key('books-by-lang', @lang))" data-type="number" order="descending"/>
          <xsl:variable name="code" select="@lang"/>
          <xsl:variable name="meta" select="$languages[@code = $code]"/>
          <section id="lang-{$code}">
            <xsl:if test="$meta/@dir">
              <xsl:attribute name="dir"><xsl:value-of select="$meta/@dir"/></xsl:attribute>
            </xsl:if>
            <h2>
              <xsl:choose>
                <xsl:when test="$meta">
                  <xsl:value-of select="$meta/@name"/> · <span lang="{$code}"><xsl:value-of select="$meta/@native"/></span>
                </xsl:when>
                <xsl:otherwise>Unknown language (<code><xsl:value-of select="$code"/></code>)</xsl:otherwise>
              </xsl:choose>
            </h2>
            <ul>
              <xsl:apply-templates select="key('books-by-lang', $code)" mode="list">
                <xsl:sort select="title" lang="{$code}"/>
              </xsl:apply-templates>
            </ul>
          </section>
        </xsl:for-each>

        <h2>Loans</h2>
        <xsl:variable name="today-n">
          <xsl:call-template name="day-number"><xsl:with-param name="date" select="$today"/></xsl:call-template>
        </xsl:variable>
        <table>
          <thead><tr><th>Due</th><th>Title</th><th>Member</th><th>Fine (€)</th></tr></thead>
          <tbody>
            <xsl:for-each select="loan">
              <xsl:sort select="translate(@due, '-', '')" data-type="number"/>
              <xsl:variable name="due-n">
                <xsl:call-template name="day-number"><xsl:with-param name="date" select="@due"/></xsl:call-template>
              </xsl:variable>
              <xsl:variable name="late" select="$today-n - $due-n"/>
              <tr>
                <xsl:attribute name="class">
                  <xsl:choose>
                    <xsl:when test="$late &gt; 14">overdue severe</xsl:when>
                    <xsl:when test="$late &gt; 0">overdue</xsl:when>
                    <xsl:otherwise>ok</xsl:otherwise>
                  </xsl:choose>
                </xsl:attribute>
                <td><time datetime="{@due}"><xsl:value-of select="@due"/></time></td>
                <td><xsl:apply-templates select="key('book-by-id', @book)" mode="title"/></td>
                <td><xsl:value-of select="translate(@member, 'abcdefghijklmnopqrstuvwxyz', 'ABCDEFGHIJKLMNOPQRSTUVWXYZ')"/></td>
                <td>
                  <xsl:choose>
                    <xsl:when test="$late &gt; 0"><xsl:value-of select="format-number($late * $fine-per-day, '#.##0,00', 'eu')"/></xsl:when>
                    <xsl:otherwise>&#x2014;</xsl:otherwise>
                  </xsl:choose>
                </td>
              </tr>
            </xsl:for-each>
          </tbody>
        </table>

        <xsl:variable name="popular-rtf">
          <xsl:for-each select="book">
            <xsl:sort select="count(key('loans-by-book', @id))" data-type="number" order="descending"/>
            <xsl:if test="position() &lt;= 3"><pick id="{@id}" loans="{count(key('loans-by-book', @id))}"/></xsl:if>
          </xsl:for-each>
        </xsl:variable>
        <h2>Most borrowed</h2>
        <ol>
          <xsl:for-each select="exsl:node-set($popular-rtf)/*">
            <xsl:variable name="id" select="@id"/>
            <li>
              <!-- key() looks in the current node's document, so switch back to the catalog first. -->
              <xsl:for-each select="$catalog">
                <xsl:apply-templates select="key('book-by-id', $id)" mode="title"/>
              </xsl:for-each>
              <xsl:text> </xsl:text>
              <xsl:call-template name="repeat">
                <xsl:with-param name="text" select="'★'"/>
                <xsl:with-param name="n" select="@loans"/>
              </xsl:call-template>
            </li>
          </xsl:for-each>
        </ol>

        <xsl:comment> generated by library-catalog-report.xsl on <xsl:value-of select="$today"/> </xsl:comment>
        <xsl:text disable-output-escaping="yes">&lt;!-- raw: &amp;copy; stays an entity --&gt;</xsl:text>
      </body>
    </html>
  </xsl:template>

  <xsl:template match="book" mode="list">
    <li>
      <xsl:apply-templates select="." mode="title"/>
      <xsl:text> by </xsl:text>
      <xsl:for-each select="author">
        <xsl:value-of select="."/>
        <xsl:if test="position() != last()">
          <xsl:choose>
            <xsl:when test="position() = last() - 1"> &amp; </xsl:when>
            <xsl:otherwise>, </xsl:otherwise>
          </xsl:choose>
        </xsl:if>
      </xsl:for-each>
      <xsl:if test="copies = 0"><xsl:text> </xsl:text><strong>(all copies out)</strong></xsl:if>
    </li>
  </xsl:template>

  <xsl:template match="book" mode="title">
    <xsl:element name="cite">
      <xsl:attribute name="lang"><xsl:value-of select="@lang"/></xsl:attribute>
      <xsl:value-of select="normalize-space(title)"/>
    </xsl:element>
  </xsl:template>

  <xsl:template match="text()" mode="list"/>
</xsl:stylesheet>
