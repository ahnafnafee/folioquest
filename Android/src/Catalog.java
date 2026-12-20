package app.folioquest.reader;

import java.util.*;
import java.util.regex.*;

final class Catalog {
    static final int PAGE_SIZE=24;
    enum Order {
        RELEVANCE("Relevance"),NUMBER("Paper number"),TITLE("Title"),AUTHOR("First author"),YEAR("Publication year"),VENUE("Venue");
        final String label;
        Order(String label){this.label=label;}
    }
    private static final Pattern PREFIX=Pattern.compile("^\\s*(\\d+)(?:[\\s._)\\-–—]+|$)");
    static final class Paper {
        final String id,filename,title,author,venue,search,normalized;
        final int number,year;
        Paper(String id,String filename,int number,String citation,String author,int year,String venue){
            this.id=id;this.filename=filename;this.author=author.trim();this.year=year;this.venue=venue.trim();
            Matcher prefix=PREFIX.matcher(filename);
            String stem=filename;
            if(prefix.find()){
                try{if(number<=0)number=Integer.parseInt(prefix.group(1));}catch(NumberFormatException ignored){}
                stem=filename.substring(prefix.end()).trim();
            }
            this.number=number;
            title=!citation.trim().isEmpty()?citation.trim():stem.isEmpty()?filename:stem;
            normalized=title.toLowerCase(Locale.ROOT);
            search=(filename+" "+title+" "+author+" "+venue+" "+(year>0?year:"")+" "+(number>0?number:"")).toLowerCase(Locale.ROOT);
        }
        int score(String q){
            return normalized.equals(q)?3:normalized.startsWith(q)?2:normalized.contains(q)?1:0;
        }
        Comparable<?> value(Order field){
            switch(field){
                case NUMBER:return number>0?number:null;
                case YEAR:return year>0?year:null;
                case AUTHOR:return author.isEmpty()?null:author;
                case VENUE:return venue.isEmpty()?null:venue;
                default:return title;
            }
        }
    }
    final List<Paper> rows;
    final EnumSet<Order> fields=EnumSet.of(Order.TITLE);
    final List<Paper> matches=new ArrayList<>();
    Order order;
    boolean descending;
    int page;
    String query="";
    Catalog(List<Paper> rows){
        this.rows=rows;
        for(Order o:Order.values())if(o!=Order.RELEVANCE)for(Paper p:rows)if(p.value(o)!=null){fields.add(o);break;}
        restore("","",false);
    }
    void restore(String q,String saved,boolean desc){
        query=q;
        boolean searching=!q.trim().isEmpty();
        if(searching)fields.add(Order.RELEVANCE);else fields.remove(Order.RELEVANCE);
        Order chosen=searching?Order.RELEVANCE:fields.contains(Order.NUMBER)?Order.NUMBER:Order.TITLE;
        for(Order o:fields)if(o.name().equals(saved))chosen=o;
        sort(chosen,chosen.name().equals(saved)?desc:chosen!=Order.TITLE);
    }
    void sort(Order next,boolean desc){
        order=next;descending=desc;
        if(next!=Order.RELEVANCE)rows.sort((x,y)->{
            Comparable<?> a=x.value(next),b=y.value(next);
            if(a==null&&b!=null)return 1;
            if(a!=null&&b==null)return -1;
            int result=a==null?0:a instanceof Integer?Integer.compare((Integer)a,(Integer)b):
                ((String)a).compareToIgnoreCase((String)b);
            if(result!=0)return desc?-result:result;
            return x.title.compareToIgnoreCase(y.title);
        });
        filter(query);
    }
    void filter(String s){
        page=0;query=s;matches.clear();
        String[] terms=s.trim().toLowerCase(Locale.ROOT).split("\\s+");
        outer:for(Paper paper:rows){
            for(String term:terms)if(!paper.search.contains(term))continue outer;
            matches.add(paper);
        }
        if(order==Order.RELEVANCE){
            String q=s.trim().toLowerCase(Locale.ROOT);
            matches.sort(Comparator.<Paper>comparingInt(p->descending?-p.score(q):p.score(q))
                .thenComparing(p->p.normalized));
        }
    }
    int pages(){return (matches.size()+PAGE_SIZE-1)/PAGE_SIZE;}
    List<Paper> current(){
        int start=page*PAGE_SIZE;
        return matches.subList(start,Math.min(matches.size(),start+PAGE_SIZE));
    }
}
